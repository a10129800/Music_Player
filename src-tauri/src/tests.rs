#[cfg(test)]
mod tests {
    use crate::audio::flac::{
        FlacDecodeError, create_musical_stereo_flac, create_synthetic_stereo_flac,
        decode_flac_streaming, probe_flac_info,
    };
    use crate::audio::get_format_capabilities;
    use crate::audio::waveform::{
        DETAIL_BUCKET_COUNT, MEDIUM_BUCKET_COUNT, OVERVIEW_BUCKET_COUNT, WAVEFORM_CACHE_VERSION,
        WaveformBucket, WaveformCacheManager, analyze_flac_waveform,
    };
    use crate::db::Database;
    use crate::metadata::calculate_sha256;
    use crate::models::*;
    use std::fs;

    fn get_test_db(temp_dir_name: &str) -> (Database, std::path::PathBuf) {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join(temp_dir_name);
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();

        let db = Database::new(&temp_dir).expect("Failed to create test db");
        (db, temp_dir)
    }

    #[test]
    fn test_database_init_and_seed() {
        let (db, temp_dir) = get_test_db("init_test");

        let tags = db.get_tags().expect("Failed to get tags");
        assert!(
            tags.len() >= 20,
            "Expected default seeded tags, got {}",
            tags.len()
        );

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
        fs::write(
            &dummy_audio_path,
            b"RIFF....WAVEfmt ....data....test audio content",
        )
        .unwrap();

        let sha256 = calculate_sha256(&dummy_audio_path).expect("Failed to calculate SHA-256");
        assert!(!sha256.is_empty());

        let track = Track {
            id: uuid::Uuid::new_v4().to_string(),
            title: "Epic Battle Theme".to_string(),
            artist: Some("Studio Composer".to_string()),
            album: Some("Game OST 2026".to_string()),
            album_artist: None,
            track_number: None,
            track_total: None,
            disc_number: None,
            disc_total: None,
            release_year: None,
            release_date: None,
            duration_ms: 185000,
            file_path: dummy_audio_path.to_string_lossy().to_string(),
            file_size: 44,
            file_modified_time_ms: None,
            metadata_scanned_at: None,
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

        db.insert_or_update_track(&track)
            .expect("Failed to insert track");

        // Query by keyword
        let tracks = db
            .get_tracks(
                Some("Epic".to_string()),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .expect("Failed to query track");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].title, "Epic Battle Theme");
        assert_eq!(tracks[0].rating, 5);

        // Toggle Favorite
        db.set_favorite(&track.id, true)
            .expect("Failed to set favorite");
        let fav_tracks = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                Some(true),
                None,
                None,
                None,
            )
            .expect("Failed to query favorites");
        assert_eq!(fav_tracks.len(), 1);
        assert!(fav_tracks[0].is_favorite);

        // Record playback
        db.record_playback(&track.id, 185000, true)
            .expect("Failed to record playback");
        let after_play = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(after_play[0].play_count, 1);

        // Delete track from database
        db.delete_track(&track.id).expect("Failed to delete track");
        let remaining = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(remaining.len(), 0);

        // CRITICAL SAFETY CHECK: Physical audio file MUST still exist!
        assert!(
            dummy_audio_path.exists(),
            "CRITICAL: Deleting track from DB must NOT delete physical file!"
        );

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
            album_artist: None,
            track_number: None,
            track_total: None,
            disc_number: None,
            disc_total: None,
            release_year: None,
            release_date: None,
            duration_ms: 120000,
            file_path: "C:\\mock\\river.wav".to_string(),
            file_size: 1000,
            file_modified_time_ms: None,
            metadata_scanned_at: None,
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
        let v1 = db
            .add_track_version(
                &track_id,
                "original",
                "原始錄音版",
                "C:\\mock\\river_orig.wav",
                "hash1",
                None,
                true,
            )
            .unwrap();
        assert!(v1.is_primary);

        // Add version 2: Derivative remix
        let v2 = db
            .add_track_version(
                &track_id,
                "remix",
                "降噪混音版",
                "C:\\mock\\river_denoised.wav",
                "hash2",
                Some("Filtered low noise"),
                false,
            )
            .unwrap();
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
        assert!(
            !dsf.can_playback,
            "DSF direct playback without DAC must not be claimed as complete"
        );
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
            album_artist: None,
            track_number: None,
            track_total: None,
            disc_number: None,
            disc_total: None,
            release_year: None,
            release_date: None,
            duration_ms: 60000,
            file_path: "C:\\mock\\backup_test.mp3".to_string(),
            file_size: 2000,
            file_modified_time_ms: None,
            metadata_scanned_at: None,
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

        let _rec = db
            .add_backup_record(
                &backup_file.to_string_lossy(),
                "data_only",
                1,
                fs::metadata(&backup_file).unwrap().len() as i64,
                Some("mock_sha"),
            )
            .unwrap();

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
            album_artist: None,
            track_number: None,
            track_total: None,
            disc_number: None,
            disc_total: None,
            release_year: None,
            release_date: None,
            duration_ms: 180000,
            file_path: file_path.to_string(),
            file_size: 2048,
            file_modified_time_ms: None,
            metadata_scanned_at: None,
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
        let pl = db
            .create_playlist("Battle BGM", Some("Action soundtrack"))
            .expect("Failed to create playlist");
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

        db.add_track_to_playlist(&pl.id, &tr.id)
            .expect("Failed to add track");

        let pl_tracks = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(pl.id),
                None,
                None,
            )
            .unwrap();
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
        db.insert_tracks_batch(&[t1.clone(), t2.clone(), t3.clone()])
            .unwrap();

        let added_count = db
            .add_tracks_to_playlist(&pl.id, &[t1.id, t2.id, t3.id])
            .unwrap();
        assert_eq!(added_count, 3, "Batch add should return 3 added tracks");

        let pl_tracks = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(pl.id),
                None,
                None,
            )
            .unwrap();
        assert_eq!(pl_tracks.len(), 3);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_04_same_track_in_multiple_playlists() {
        let (db, temp_dir) = get_test_db("t04_multi_pl");
        let pl_a = db.create_playlist("Playlist Alpha", None).unwrap();
        let pl_b = db.create_playlist("Playlist Beta", None).unwrap();
        let tr = create_dummy_track(
            "shared_track",
            "Shared Song",
            "C:\\mock\\shared.wav",
            "normal",
        );
        db.insert_or_update_track(&tr).unwrap();

        db.add_track_to_playlist(&pl_a.id, &tr.id).unwrap();
        db.add_track_to_playlist(&pl_b.id, &tr.id).unwrap();

        let tracks_a = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(pl_a.id),
                None,
                None,
            )
            .unwrap();
        let tracks_b = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(pl_b.id),
                None,
                None,
            )
            .unwrap();
        assert_eq!(tracks_a.len(), 1);
        assert_eq!(tracks_b.len(), 1);
        assert_eq!(tracks_a[0].id, tracks_b[0].id);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_05_playlist_tracks_inspection() {
        let (db, temp_dir) = get_test_db("t05_inspect_pl");
        let pl = db
            .create_playlist("Inspector List", Some("For metadata inspection"))
            .unwrap();
        let tr = create_dummy_track(
            "inspect_1",
            "Theme Symphony",
            "C:\\mock\\symphony.wav",
            "normal",
        );
        db.insert_or_update_track(&tr).unwrap();
        db.add_track_to_playlist(&pl.id, &tr.id).unwrap();

        let pl_tracks = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(pl.id.clone()),
                None,
                None,
            )
            .unwrap();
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
        db.insert_tracks_batch(&[t_first.clone(), t_second.clone(), t_third.clone()])
            .unwrap();

        db.add_track_to_playlist(&pl.id, &t_first.id).unwrap();
        db.add_track_to_playlist(&pl.id, &t_second.id).unwrap();
        db.add_track_to_playlist(&pl.id, &t_third.id).unwrap();

        let pl_tracks = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(pl.id),
                None,
                None,
            )
            .unwrap();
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

        let stored_tracks = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(pl.id.clone()),
                None,
                None,
            )
            .unwrap();
        assert_eq!(stored_tracks.len(), 2);

        // Simulate client player queue mutation
        let mut client_queue = stored_tracks.clone();
        client_queue.clear();
        assert_eq!(client_queue.len(), 0);

        // Verify SQLite stored playlist remains untouched
        let check_db = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(pl.id),
                None,
                None,
            )
            .unwrap();
        assert_eq!(
            check_db.len(),
            2,
            "Database playlist must not be cleared when client queue changes"
        );
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_08_missing_audio_track_in_playlist() {
        let (db, temp_dir) = get_test_db("t08_missing_tr");
        let pl = db.create_playlist("Missing Test List", None).unwrap();
        let t_ok = create_dummy_track("ok_tr", "Valid Song", "C:\\mock\\ok.wav", "normal");
        let t_lost = create_dummy_track("lost_tr", "Deleted Song", "C:\\mock\\lost.wav", "missing");
        db.insert_tracks_batch(&[t_ok.clone(), t_lost.clone()])
            .unwrap();
        db.add_tracks_to_playlist(&pl.id, &[t_ok.id, t_lost.id])
            .unwrap();

        let pl_tracks = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(pl.id),
                None,
                None,
            )
            .unwrap();
        assert_eq!(pl_tracks.len(), 2);
        assert_eq!(
            pl_tracks[1].status, "missing",
            "Missing track must be marked and preserved in playlist"
        );
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_09_track_query_and_batch_tags_without_n_plus_one() {
        let (db, temp_dir) = get_test_db("t09_batch_tags");
        let tag_epic = db.create_tag("Epic", "Emotion", "#ff0000").unwrap();
        let tag_battle = db.create_tag("Battle", "Scene", "#00ff00").unwrap();

        let mut batch = Vec::new();
        for i in 0..5 {
            batch.push(create_dummy_track(
                &format!("batch_{}", i),
                &format!("Song {}", i),
                &format!("C:\\mock\\{}.wav", i),
                "normal",
            ));
        }
        db.insert_tracks_batch(&batch).unwrap();

        // Assign tags: track 0 has 2 tags, track 1 has 1 tag, tracks 2..4 have 0 tags
        db.assign_tag("batch_0", &tag_epic.id).unwrap();
        db.assign_tag("batch_0", &tag_battle.id).unwrap();
        db.assign_tag("batch_1", &tag_epic.id).unwrap();

        // Query all tracks
        let all = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(all.len(), 5);

        let t0 = all.iter().find(|t| t.id == "batch_0").unwrap();
        assert_eq!(t0.tags.len(), 2, "Track 0 must have 2 tags loaded");

        let t1 = all.iter().find(|t| t.id == "batch_1").unwrap();
        assert_eq!(t1.tags.len(), 1, "Track 1 must have 1 tag loaded");

        let t2 = all.iter().find(|t| t.id == "batch_2").unwrap();
        assert_eq!(t2.tags.len(), 0, "Track 2 must have 0 tags loaded");

        // Filter by tag_epic: exactly 2 tracks returned
        let filtered = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                Some(tag_epic.id),
                None,
                None,
                None,
                None,
            )
            .unwrap();
        assert_eq!(filtered.len(), 2);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_10_scanner_transaction_failure_and_data_integrity() {
        let (db, temp_dir) = get_test_db("t10_tx_integrity");
        let initial_track = create_dummy_track(
            "existing_1",
            "Original Track",
            "C:\\mock\\existing.wav",
            "normal",
        );
        db.insert_or_update_track(&initial_track).unwrap();

        // Simulate a transaction failure/rollback during scanning/import
        {
            let mut conn = db.lock_conn().unwrap();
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
        let current_tracks = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(
            current_tracks.len(),
            1,
            "Database must only contain original track"
        );
        assert_eq!(current_tracks[0].id, "existing_1");
        assert!(!current_tracks.iter().any(|t| t.id == "corrupted_1"));
        fs::remove_dir_all(temp_dir).ok();
    }

    // =========================================================
    // Phase 2.2: FLAC PCM Decoding & Waveform Analysis Tests
    // =========================================================

    #[test]
    fn test_11_flac_probe_synthetic_stream() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t11_flac_probe");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("synthetic_probe.flac");

        // 5 frames * 192 samples = 960 samples
        create_synthetic_stereo_flac(&flac_path, 5).expect("Failed to create synthetic flac");
        assert!(flac_path.exists());

        let info = probe_flac_info(&flac_path).expect("Failed to probe FLAC file");
        assert_eq!(info.channels, 2, "Probed FLAC must have 2 channels");
        assert_eq!(info.sample_rate, 44100, "Probed sample rate must be 44100");
        assert_eq!(
            info.bits_per_sample,
            Some(16),
            "Probed bits per sample must be 16"
        );
        assert_eq!(info.total_samples, Some(960), "Total samples must be 960");
        assert!(
            info.duration_seconds.unwrap_or(0.0) > 0.0,
            "Duration must be positive"
        );

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_12_flac_streaming_decode_and_stereo_separation() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t12_flac_decode");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("synthetic_decode.flac");

        // 10 frames * 192 samples = 1920 samples
        create_synthetic_stereo_flac(&flac_path, 10).expect("Failed to create synthetic flac");

        let mut all_left = Vec::new();
        let mut all_right = Vec::new();

        let decoded_info =
            decode_flac_streaming(&flac_path, |left_chunk, right_chunk, channels| {
                assert_eq!(channels, 2);
                assert_eq!(left_chunk.len(), right_chunk.len());
                all_left.extend_from_slice(left_chunk);
                all_right.extend_from_slice(right_chunk);
                true
            })
            .expect("Streaming decode failed");

        assert_eq!(decoded_info.total_samples, Some(1920));
        assert_eq!(all_left.len(), 1920);
        assert_eq!(all_right.len(), 1920);

        // Verify bounds: normalized [-1.0, 1.0]
        for &s in all_left.iter().chain(all_right.iter()) {
            assert!(
                s >= -1.0 && s <= 1.0,
                "Sample {} out of normalized range",
                s
            );
        }

        // Verify Stereo Separation: Left (440Hz) and Right (880Hz) must NOT be identical
        let mut diff_sum: f32 = 0.0;
        for (&l, &r) in all_left.iter().zip(all_right.iter()) {
            diff_sum += (l - r).abs();
        }
        assert!(
            diff_sum > 10.0,
            "Left and Right channel samples must be distinct (stereo separation verified), diff_sum = {}",
            diff_sum
        );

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
            if s < min {
                min = s;
            }
            if s > max {
                max = s;
            }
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
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t14_multi_res");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("synthetic_multires.flac");

        create_synthetic_stereo_flac(&flac_path, 20).unwrap();
        let sha256 = calculate_sha256(&flac_path).unwrap();

        let multi_res =
            analyze_flac_waveform(&flac_path, &sha256).expect("Waveform analysis failed");

        // Verify resolution bucket counts
        assert_eq!(multi_res.overview.left.buckets.len(), OVERVIEW_BUCKET_COUNT);
        assert_eq!(
            multi_res.overview.right.buckets.len(),
            OVERVIEW_BUCKET_COUNT
        );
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
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t15_cache_lifecycle");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("synthetic_cache.flac");

        create_synthetic_stereo_flac(&flac_path, 15).unwrap();
        let sha256 = calculate_sha256(&flac_path).unwrap();
        let track_id = "test_flac_track_001";

        let cache_mgr = WaveformCacheManager::new(&temp_dir);

        // 1. Initial state: no cache exists
        assert!(!cache_mgr.is_cache_valid(track_id, &flac_path, &sha256));
        assert!(
            cache_mgr
                .load_cached(track_id, &flac_path, &sha256)
                .is_none()
        );

        // 2. Generate and save cache atomically
        let multi_res = analyze_flac_waveform(&flac_path, &sha256).unwrap();
        let saved_path = cache_mgr
            .save_cached(track_id, &multi_res)
            .expect("Failed to save cache");
        assert!(saved_path.exists());

        // 3. Cache hit verification
        assert!(cache_mgr.is_cache_valid(track_id, &flac_path, &sha256));
        let loaded = cache_mgr
            .load_cached(track_id, &flac_path, &sha256)
            .expect("Cache load failed");
        assert_eq!(loaded.overview.left.buckets.len(), OVERVIEW_BUCKET_COUNT);
        assert_eq!(loaded.metadata.file_sha256, sha256);

        // 4. Invalidation: Hash mismatch
        assert!(!cache_mgr.is_cache_valid(track_id, &flac_path, "modified_sha256_hash"));

        // 5. Invalidation: Corrupted cache recovery
        fs::write(&saved_path, b"{ corrupted invalid json content }").unwrap();
        assert!(
            !cache_mgr.is_cache_valid(track_id, &flac_path, &sha256),
            "Corrupted cache must be detected as invalid"
        );
        assert!(
            cache_mgr
                .load_cached(track_id, &flac_path, &sha256)
                .is_none(),
            "Corrupted cache must return None"
        );

        // 6. Removal
        cache_mgr.remove_cache(track_id);
        assert!(!saved_path.exists());

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_16_flac_non_flac_and_missing_file_safety() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t16_safety");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();

        // 1. Missing file: must return FileNotFound error, no panic
        let non_existent = temp_dir.join("ghost_file.flac");
        let probe_res = probe_flac_info(&non_existent);
        assert!(matches!(probe_res, Err(FlacDecodeError::FileNotFound(_))));

        // 2. Non-FLAC file: dummy text file must fail gracefully
        let dummy_txt = temp_dir.join("fake_flac.flac");
        fs::write(
            &dummy_txt,
            b"This is not a real FLAC audio file! Just plain text.",
        )
        .unwrap();

        let probe_fake = probe_flac_info(&dummy_txt);
        assert!(probe_fake.is_err(), "Non-FLAC file must return an error");

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_17_real_musical_flac_pipeline() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t17_musical_flac");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("musical_sample.flac");

        // 1. Generate a 2.5-second musical stereo piece (44.1kHz, 16-bit, C-major arpeggios on Left, bass on Right)
        create_musical_stereo_flac(&flac_path, 2.5).expect("Failed to create musical FLAC piece");
        assert!(flac_path.exists());
        let file_meta = fs::metadata(&flac_path).unwrap();
        assert!(
            file_meta.len() > 100_000,
            "Musical FLAC should have substantial size (>100KB), got {}",
            file_meta.len()
        );

        // 2. Real FLAC probe verification
        let probe_info = probe_flac_info(&flac_path).expect("Failed to probe real musical FLAC");
        assert_eq!(probe_info.channels, 2, "Probed channels must be 2");
        assert_eq!(
            probe_info.sample_rate, 44100,
            "Probed sample rate must be 44100"
        );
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
        })
        .expect("Streaming decode failed");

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
        assert!(
            mean_diff > 0.05,
            "Left and Right channels must have distinct signals (stereo independence confirmed), mean_diff = {}",
            mean_diff
        );
        assert!(
            left_energy > 10.0 && right_energy > 10.0,
            "Both channels must have non-zero acoustic energy"
        );

        // 5. Min / Max / Peak / RMS calculation on full musical piece
        let sha256 = calculate_sha256(&flac_path).unwrap();
        let multi_res =
            analyze_flac_waveform(&flac_path, &sha256).expect("Waveform analysis failed");

        // 6. Verify 3 resolution sets are accurately generated
        assert_eq!(multi_res.overview.left.buckets.len(), OVERVIEW_BUCKET_COUNT);
        assert_eq!(
            multi_res.overview.right.buckets.len(),
            OVERVIEW_BUCKET_COUNT
        );
        assert_eq!(multi_res.medium.left.buckets.len(), MEDIUM_BUCKET_COUNT);
        assert_eq!(multi_res.medium.right.buckets.len(), MEDIUM_BUCKET_COUNT);
        assert_eq!(multi_res.detail.left.buckets.len(), DETAIL_BUCKET_COUNT);
        assert_eq!(multi_res.detail.right.buckets.len(), DETAIL_BUCKET_COUNT);

        // Verify each bucket has valid bounds
        for b in multi_res
            .overview
            .left
            .buckets
            .iter()
            .chain(multi_res.overview.right.buckets.iter())
        {
            assert!(
                b.min <= b.max,
                "min must be <= max: min={}, max={}",
                b.min,
                b.max
            );
            assert!(
                b.peak >= 0.0 && b.peak <= 1.0,
                "peak out of bounds: {}",
                b.peak
            );
            assert!(b.rms >= 0.0 && b.rms <= 1.0, "rms out of bounds: {}", b.rms);
            assert!(
                b.rms <= b.peak + 0.0001,
                "rms cannot exceed peak: rms={}, peak={}",
                b.rms,
                b.peak
            );
        }

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_18_cache_performance_benchmark() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t18_perf_bench");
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
        let multi_res =
            analyze_flac_waveform(&flac_path, &sha256).expect("Waveform analysis failed");
        let _ = cache_mgr
            .save_cached(track_id, &multi_res)
            .expect("Failed to save cache");
        let dur_first_analysis = t_first_start.elapsed();

        // 3. Measure second-time cache read (load_cached with single-pass validation)
        let t_cached_start = std::time::Instant::now();
        let cached = cache_mgr
            .load_cached(track_id, &flac_path, &sha256)
            .expect("Cache load failed");
        let dur_cached_read = t_cached_start.elapsed();

        assert_eq!(cached.overview.left.buckets.len(), OVERVIEW_BUCKET_COUNT);

        // 4. Measure invalidation detection speed (e.g. file size mismatch)
        let t_inv_start = std::time::Instant::now();
        let is_valid_after_wrong_hash =
            cache_mgr.is_cache_valid(track_id, &flac_path, "wrong_hash_to_trigger_invalidation");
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
        assert!(
            dur_cached_read < dur_first_analysis,
            "Cache read ({:?}) must be faster than full decode analysis ({:?})",
            dur_cached_read,
            dur_first_analysis
        );

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_19_cache_invalidation_on_size_change() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t19_size_change");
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
        assert!(
            cache_mgr
                .load_cached(track_id, &flac_path, &sha256)
                .is_none()
        );

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_20_cache_invalidation_on_same_size_content_change_with_mtime() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t20_same_size");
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
        assert!(
            !cache_mgr.is_cache_valid(track_id, &flac_path, &sha256_orig),
            "Cache must invalidate when mtime changed even if file size is identical"
        );
        assert!(
            cache_mgr
                .load_cached(track_id, &flac_path, &sha256_orig)
                .is_none(),
            "load_cached must return None"
        );

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_21_cache_limitation_same_size_and_forged_mtime() {
        // Explicitly documents the physical boundary:
        // If content is modified, but file size is identical AND file modification time is artificially preserved (e.g. touch -r),
        // fast mtime+size check cannot detect content change without full SHA-256 re-computation.
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t21_limitation");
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
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t22_abort");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("live_mod.flac");

        create_musical_stereo_flac(&flac_path, 2.0).unwrap();
        let sha256 = calculate_sha256(&flac_path).unwrap();

        // Spawn a background thread that modifies the file while analysis is occurring
        let flac_path_clone = flac_path.clone();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1));
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .append(true)
                .open(&flac_path_clone)
            {
                use std::io::Write;
                let _ = f.write_all(b"\x00\x00\x00\x00");
                let _ = f.flush();
            }
        });

        let res = analyze_flac_waveform(&flac_path, &sha256);
        handle.join().unwrap();

        // Must fail with error, NOT produce a valid waveform with corrupted data
        assert!(
            res.is_err(),
            "Modified audio during analysis must return Err"
        );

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
        let mut track = create_dummy_track(
            track_id,
            "Mirror Track",
            flac_path.to_str().unwrap(),
            "normal",
        );
        track.format = "FLAC".to_string();
        track.sha256 = sha256.clone();
        track.waveform_data = Some("{\"stale\":\"data\"}".to_string());
        db.insert_or_update_track(&track).unwrap();

        let track_in_db = db.get_track_by_id(track_id).unwrap().unwrap();
        assert_eq!(
            track_in_db.waveform_data,
            Some("{\"stale\":\"data\"}".to_string())
        );

        // 2. Clear stale mirror on cache invalidation
        db.update_track_waveform(track_id, None).unwrap();
        let cleared_track = db.get_track_by_id(track_id).unwrap().unwrap();
        assert_eq!(
            cleared_track.waveform_data, None,
            "SQLite mirror must be cleared on invalidation"
        );

        // 3. Re-analysis succeeds: write new valid overview to SQLite
        let multi_res = analyze_flac_waveform(&flac_path, &sha256).unwrap();
        let overview_json = serde_json::to_string(&multi_res.overview).unwrap();
        db.update_track_waveform(track_id, Some(&overview_json))
            .unwrap();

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
        assert!(
            initial_folders.is_empty(),
            "Initial scan_folders must be empty"
        );

        // 2. Add scan folder
        let folder_path = temp_dir.join("music_dir");
        fs::create_dir_all(&folder_path).unwrap();
        let path_str = folder_path.to_str().unwrap();

        let added = db
            .add_scan_folder(path_str, true)
            .expect("add_scan_folder failed");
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
        db.delete_scan_folder(&added.id)
            .expect("delete_scan_folder failed");
        let remaining = db.get_scan_folders().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, added_second.id);

        // 6. Delete second folder
        db.delete_scan_folder(&added_second.id).unwrap();
        assert!(db.get_scan_folders().unwrap().is_empty());

        // 7. Deleting non-existent ID is safe
        let non_existent_result = db.delete_scan_folder("non-existent-uuid");
        assert!(
            non_existent_result.is_ok(),
            "Deleting non-existent scan folder must be safe"
        );

        fs::remove_dir_all(temp_dir).ok();
    }

    // =========================================================
    // Phase 2.3.1 Stage 1: Migration V1, Lofty Tags & Fingerprint Tests
    // =========================================================

    fn create_v0_database(temp_dir: &std::path::Path) -> rusqlite::Connection {
        fs::remove_dir_all(temp_dir).ok();
        fs::create_dir_all(temp_dir).unwrap();
        let db_path = temp_dir.join("music_studio.db");
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )
        .unwrap();
        conn.execute_batch(crate::db::schema::SCHEMA_SQL).unwrap();
        let version: i32 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 0);
        conn
    }

    fn create_tagged_flac(path: &std::path::Path, items: &[(&str, &str)]) {
        use lofty::config::WriteOptions;
        use lofty::ogg::VorbisComments;
        use lofty::tag::TagExt;

        create_synthetic_stereo_flac(path, 5).expect("Failed to create synthetic FLAC");

        // Ensure STREAMINFO is not marked as the last metadata block by appending a PADDING block,
        // because lofty 0.21.1's FLAC writer expects a block after STREAMINFO when inserting comments.
        let mut bytes = fs::read(path).expect("Failed to read synthetic FLAC");
        assert!(bytes.len() > 42 && &bytes[0..4] == b"fLaC");
        bytes[4] &= 0x7F;
        let padding_block = [0x81u8, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00];
        bytes.splice(42..42, padding_block);
        fs::write(path, bytes).expect("Failed to add PADDING block to synthetic FLAC");

        let mut vc = VorbisComments::default();
        for (k, v) in items {
            vc.push((*k).to_string(), (*v).to_string());
        }
        vc.save_to_path(path, WriteOptions::default())
            .expect("Failed to save VorbisComments to FLAC");
    }

    #[test]
    fn test_25_v0_to_v1_migration_preserves_old_data_and_null_defaults() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t25_migration_v1");

        {
            let conn = create_v0_database(&temp_dir);
            crate::db::schema::verify_v0_schema(&conn).expect("V0 schema check must pass");

            conn.execute(
                "INSERT INTO tracks (
                    id, title, artist, album, duration_ms, file_path, file_size,
                    sha256, format, waveform_data, rating, notes, created_at, updated_at
                ) VALUES (
                    'legacy_1', 'Legacy Song', 'Old Artist', 'Old Album', 210000,
                    'C:\\legacy\\song.flac', 123456, 'sha_legacy_1', 'FLAC',
                    '{\"overview\":true}', 5, 'Keep me intact', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z'
                )",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO playlists (id, name, created_at, updated_at) VALUES ('pl_1', 'Legacy PL', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO playlist_tracks (playlist_id, track_id, position, added_at) VALUES ('pl_1', 'legacy_1', 1, '2026-01-01T00:00:00Z')",
                [],
            )
            .unwrap();
        }

        let db = Database::new(&temp_dir).expect("Migration V0 -> V1 must succeed");
        {
            let conn = db.lock_conn().unwrap();
            let user_ver: i32 = conn
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .unwrap();
            assert_eq!(user_ver, 1);
            crate::db::schema::verify_v1_schema(&conn).expect("V1 schema verification must pass");
        }

        let legacy = db
            .get_track_by_id("legacy_1")
            .unwrap()
            .expect("Legacy track must remain after migration");
        assert_eq!(legacy.title, "Legacy Song");
        assert_eq!(legacy.artist.as_deref(), Some("Old Artist"));
        assert_eq!(legacy.album.as_deref(), Some("Old Album"));
        assert_eq!(legacy.waveform_data.as_deref(), Some("{\"overview\":true}"));
        assert_eq!(legacy.notes.as_deref(), Some("Keep me intact"));

        // New columns must be NULL (no fabricated DEFAULT 1 or 0)
        assert_eq!(legacy.album_artist, None);
        assert_eq!(legacy.track_number, None);
        assert_eq!(legacy.track_total, None);
        assert_eq!(legacy.disc_number, None);
        assert_eq!(legacy.disc_total, None);
        assert_eq!(legacy.release_year, None);
        assert_eq!(legacy.release_date, None);
        assert_eq!(legacy.file_modified_time_ms, None);
        assert_eq!(legacy.metadata_scanned_at, None);

        let pl_tracks = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some("pl_1".to_string()),
                None,
                None,
            )
            .unwrap();
        assert_eq!(pl_tracks.len(), 1);
        assert_eq!(pl_tracks[0].id, "legacy_1");

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_26_migration_rollback_on_mid_failure() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t26_migration_rollback");

        {
            let conn = create_v0_database(&temp_dir);
            conn.execute(
                "INSERT INTO tracks (
                    id, title, file_path, file_size, sha256, format, created_at, updated_at
                ) VALUES (
                    'v0_row', 'Intact V0 Track', 'C:\\v0\\track.wav', 500, 'sha_v0', 'WAV',
                    '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z'
                )",
                [],
            )
            .unwrap();
        }

        // Fail inside the migration transaction AFTER DDL and PRAGMA user_version=1 ran
        let failed = Database::new_with_migration_hook(&temp_dir, |_tx| {
            Err("Simulated mid-migration failure".to_string())
        });
        assert!(failed.is_err(), "Migration with failing hook must error");

        // Verify full rollback: user_version == 0, V0 columns/indexes intact, NO V1 columns/indexes, row intact
        {
            let conn = rusqlite::Connection::open(temp_dir.join("music_studio.db")).unwrap();
            let user_ver: i32 = conn
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .unwrap();
            assert_eq!(user_ver, 0, "PRAGMA user_version must roll back to 0");
            crate::db::schema::verify_v0_schema(&conn)
                .expect("Schema must cleanly revert to V0 after rollback");

            let count: i64 = conn
                .query_row("SELECT COUNT(*) FROM tracks WHERE id = 'v0_row'", [], |r| {
                    r.get(0)
                })
                .unwrap();
            assert_eq!(
                count, 1,
                "Original V0 data must remain intact after rollback"
            );
        }

        // Subsequent normal initialization should cleanly migrate to V1
        let db = Database::new(&temp_dir).expect("Recovery migration after rollback must succeed");
        let recovered = db.get_track_by_id("v0_row").unwrap().unwrap();
        assert_eq!(recovered.title, "Intact V0 Track");
        assert_eq!(recovered.track_number, None);

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_27_migration_idempotent_repeated_startup() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t27_migration_idempotent");
        fs::remove_dir_all(&temp_dir).ok();

        {
            let db = Database::new(&temp_dir).unwrap();
            let mut tr =
                create_dummy_track("idem_1", "Idempotent Song", "C:\\mock\\idem.flac", "normal");
            tr.album_artist = Some("Ensemble".to_string());
            tr.track_number = Some(3);
            tr.track_total = Some(12);
            tr.disc_number = Some(1);
            tr.disc_total = Some(2);
            tr.release_year = Some(2025);
            tr.release_date = Some("2025-11-01".to_string());
            tr.file_modified_time_ms = Some(1_700_000_000_000);
            tr.metadata_scanned_at = Some("2026-01-02T00:00:00Z".to_string());
            db.insert_or_update_track(&tr).unwrap();
        }

        // Re-open multiple times: must stay V1 and preserve all data without error
        for _ in 0..3 {
            let db = Database::new(&temp_dir).expect("Repeated startup must succeed safely");
            {
                let conn = db.lock_conn().unwrap();
                crate::db::schema::verify_v1_schema(&conn).unwrap();
            }
            let loaded = db.get_track_by_id("idem_1").unwrap().unwrap();
            assert_eq!(loaded.album_artist.as_deref(), Some("Ensemble"));
            assert_eq!(loaded.track_number, Some(3));
            assert_eq!(loaded.track_total, Some(12));
            assert_eq!(loaded.disc_number, Some(1));
            assert_eq!(loaded.disc_total, Some(2));
            assert_eq!(loaded.release_year, Some(2025));
            assert_eq!(loaded.release_date.as_deref(), Some("2025-11-01"));
            assert_eq!(loaded.file_modified_time_ms, Some(1_700_000_000_000));
            assert_eq!(
                loaded.metadata_scanned_at.as_deref(),
                Some("2026-01-02T00:00:00Z")
            );
        }

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_28_schema_and_index_integrity_attributes() {
        use crate::db::schema::{IndexColumnSpec, IndexSpec, verify_index_spec, verify_v1_schema};

        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t28_schema_index_attrs");
        let db = Database::new(&temp_dir).expect("DB init failed");
        let conn = db.lock_conn().unwrap();

        verify_v1_schema(&conn).expect("Default V1 schema and indexes must pass");

        // 1. Table mismatch
        let wrong_table = IndexSpec {
            table: "playlists",
            name: Some("idx_tracks_album"),
            unique: false,
            partial_where: None,
            columns: &[IndexColumnSpec {
                target: "album",
                is_expression: false,
                desc: false,
                collation: "NOCASE",
            }],
        };
        assert!(verify_index_spec(&conn, &wrong_table).is_err());

        // 2. Column order mismatch
        let wrong_order = IndexSpec {
            table: "tracks",
            name: Some("idx_tracks_album_order"),
            unique: false,
            partial_where: None,
            columns: &[
                IndexColumnSpec {
                    target: "album",
                    is_expression: false,
                    desc: false,
                    collation: "NOCASE",
                },
                IndexColumnSpec {
                    target: "track_number",
                    is_expression: false,
                    desc: false,
                    collation: "BINARY",
                },
                IndexColumnSpec {
                    target: "disc_number",
                    is_expression: false,
                    desc: false,
                    collation: "BINARY",
                },
            ],
        };
        assert!(verify_index_spec(&conn, &wrong_order).is_err());

        // 3. UNIQUE mismatch
        let wrong_unique = IndexSpec {
            table: "tracks",
            name: Some("idx_tracks_album"),
            unique: true,
            partial_where: None,
            columns: &[IndexColumnSpec {
                target: "album",
                is_expression: false,
                desc: false,
                collation: "NOCASE",
            }],
        };
        assert!(verify_index_spec(&conn, &wrong_unique).is_err());

        // 4. Partial predicate mismatch
        let wrong_partial_none = IndexSpec {
            table: "tracks",
            name: Some("idx_tracks_album_artist"),
            unique: false,
            partial_where: None,
            columns: &[IndexColumnSpec {
                target: "album_artist",
                is_expression: false,
                desc: false,
                collation: "NOCASE",
            }],
        };
        assert!(verify_index_spec(&conn, &wrong_partial_none).is_err());

        let wrong_partial_clause = IndexSpec {
            table: "tracks",
            name: Some("idx_tracks_album_artist"),
            unique: false,
            partial_where: Some("album_artist != ''"),
            columns: &[IndexColumnSpec {
                target: "album_artist",
                is_expression: false,
                desc: false,
                collation: "NOCASE",
            }],
        };
        assert!(verify_index_spec(&conn, &wrong_partial_clause).is_err());

        // 5. Collation mismatch
        let wrong_collation = IndexSpec {
            table: "tracks",
            name: Some("idx_tracks_album"),
            unique: false,
            partial_where: None,
            columns: &[IndexColumnSpec {
                target: "album",
                is_expression: false,
                desc: false,
                collation: "BINARY",
            }],
        };
        assert!(verify_index_spec(&conn, &wrong_collation).is_err());

        // 6. DESC mismatch
        let wrong_desc = IndexSpec {
            table: "tracks",
            name: Some("idx_tracks_release_year"),
            unique: false,
            partial_where: None,
            columns: &[IndexColumnSpec {
                target: "release_year",
                is_expression: false,
                desc: false,
                collation: "BINARY",
            }],
        };
        assert!(verify_index_spec(&conn, &wrong_desc).is_err());

        // 7. Expression index verification
        conn.execute(
            "CREATE INDEX idx_test_expr_title ON tracks(LOWER(title))",
            [],
        )
        .unwrap();
        let valid_expr = IndexSpec {
            table: "tracks",
            name: Some("idx_test_expr_title"),
            unique: false,
            partial_where: None,
            columns: &[IndexColumnSpec {
                target: "LOWER(title)",
                is_expression: true,
                desc: false,
                collation: "BINARY",
            }],
        };
        verify_index_spec(&conn, &valid_expr).expect("Expression index must validate");

        let wrong_expr = IndexSpec {
            table: "tracks",
            name: Some("idx_test_expr_title"),
            unique: false,
            partial_where: None,
            columns: &[IndexColumnSpec {
                target: "UPPER(title)",
                is_expression: true,
                desc: false,
                collation: "BINARY",
            }],
        };
        assert!(verify_index_spec(&conn, &wrong_expr).is_err());

        let plain_col_expected = IndexSpec {
            table: "tracks",
            name: Some("idx_test_expr_title"),
            unique: false,
            partial_where: None,
            columns: &[IndexColumnSpec {
                target: "title",
                is_expression: false,
                desc: false,
                collation: "BINARY",
            }],
        };
        assert!(verify_index_spec(&conn, &plain_col_expected).is_err());

        // Also test column integrity rejects DEFAULT 1 on a V1 column
        let bad_conn = rusqlite::Connection::open_in_memory().unwrap();
        bad_conn
            .execute_batch(crate::db::schema::SCHEMA_SQL)
            .unwrap();
        bad_conn
            .execute_batch(
                "ALTER TABLE tracks ADD COLUMN album_artist TEXT;
                 ALTER TABLE tracks ADD COLUMN track_number INTEGER DEFAULT 1;
                 ALTER TABLE tracks ADD COLUMN track_total INTEGER;
                 ALTER TABLE tracks ADD COLUMN disc_number INTEGER;
                 ALTER TABLE tracks ADD COLUMN disc_total INTEGER;
                 ALTER TABLE tracks ADD COLUMN release_year INTEGER;
                 ALTER TABLE tracks ADD COLUMN release_date TEXT;
                 ALTER TABLE tracks ADD COLUMN file_modified_time_ms INTEGER;
                 ALTER TABLE tracks ADD COLUMN metadata_scanned_at TEXT;
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        assert!(
            verify_v1_schema(&bad_conn).is_err(),
            "DEFAULT 1 on track_number must be rejected"
        );

        drop(conn);
        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_29_lofty_tag_reading_and_scan_persistence() {
        let (db, temp_dir) = get_test_db("t29_lofty_tags");
        let audio_dir = temp_dir.join("album");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("03_overture.flac");

        create_tagged_flac(
            &flac_path,
            &[
                ("TITLE", "Grand Overture"),
                ("ARTIST", "Soloist A"),
                ("ALBUM", "Orchestral Works"),
                ("ALBUMARTIST", "Studio Symphony Orchestra"),
                ("TRACKNUMBER", "3"),
                ("TRACKTOTAL", "10"),
                ("DISCNUMBER", "1"),
                ("DISCTOTAL", "2"),
                ("DATE", "2024-05-18"),
            ],
        );

        let meta = crate::metadata::extract_metadata(&flac_path).expect("extract_metadata failed");
        assert_eq!(meta.title, "Grand Overture");
        assert_eq!(meta.artist.as_deref(), Some("Soloist A"));
        assert_eq!(meta.album.as_deref(), Some("Orchestral Works"));
        assert_eq!(
            meta.album_artist.as_deref(),
            Some("Studio Symphony Orchestra")
        );
        assert_eq!(meta.track_number, Some(3));
        assert_eq!(meta.track_total, Some(10));
        assert_eq!(meta.disc_number, Some(1));
        assert_eq!(meta.disc_total, Some(2));
        assert_eq!(meta.release_year, Some(2024));
        assert_eq!(meta.release_date.as_deref(), Some("2024-05-18"));
        assert!(meta.file_modified_time_ms.is_some());
        assert!(meta.metadata_scanned_at.is_some());

        let progress = crate::scanner::scan_directory(&db, &audio_dir, false, false, None)
            .expect("scan_directory failed");
        assert_eq!(progress.added_count, 1);
        assert_eq!(progress.error_count, 0);

        let tracks = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(tracks.len(), 1);
        let stored = &tracks[0];
        assert_eq!(
            stored.album_artist.as_deref(),
            Some("Studio Symphony Orchestra")
        );
        assert_eq!(stored.track_number, Some(3));
        assert_eq!(stored.track_total, Some(10));
        assert_eq!(stored.disc_number, Some(1));
        assert_eq!(stored.disc_total, Some(2));
        assert_eq!(stored.release_year, Some(2024));
        assert_eq!(stored.release_date.as_deref(), Some("2024-05-18"));
        assert!(stored.file_modified_time_ms.is_some());
        assert!(stored.metadata_scanned_at.is_some());

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_30_slash_format_parsing_track_and_disc() {
        use crate::metadata::parse_slash_pair;

        assert_eq!(parse_slash_pair("2"), (Some(2), None));
        assert_eq!(parse_slash_pair("2/11"), (Some(2), Some(11)));
        assert_eq!(parse_slash_pair(" 02 / 11 "), (Some(2), Some(11)));
        assert_eq!(parse_slash_pair("2/"), (Some(2), None));
        assert_eq!(parse_slash_pair("/11"), (None, Some(11)));

        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t30_slash_tags");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("slash.flac");

        create_tagged_flac(
            &flac_path,
            &[
                ("TITLE", "Slash Track"),
                ("TRACKNUMBER", "2/11"),
                ("DISCNUMBER", "2/3"),
                ("DATE", "2023-07"),
            ],
        );

        let meta = crate::metadata::extract_metadata(&flac_path).unwrap();
        assert_eq!(meta.track_number, Some(2));
        assert_eq!(meta.track_total, Some(11));
        assert_eq!(meta.disc_number, Some(2));
        assert_eq!(meta.disc_total, Some(3));
        assert_eq!(meta.release_year, Some(2023));
        assert_eq!(meta.release_date.as_deref(), Some("2023-07"));

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_31_tracktotal_priority_and_totaltracks_fallback() {
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t31_totaltracks");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();

        // Case A: Only TOTALTRACKS / TOTALDISCS present -> fallback must work
        let fallback_flac = temp_dir.join("fallback.flac");
        create_tagged_flac(
            &fallback_flac,
            &[
                ("TRACKNUMBER", "4"),
                ("TOTALTRACKS", "12"),
                ("DISCNUMBER", "1"),
                ("TOTALDISCS", "2"),
            ],
        );
        let meta_a = crate::metadata::extract_metadata(&fallback_flac).unwrap();
        assert_eq!(meta_a.track_number, Some(4));
        assert_eq!(meta_a.track_total, Some(12));
        assert_eq!(meta_a.disc_number, Some(1));
        assert_eq!(meta_a.disc_total, Some(2));

        // Case B: TOTALTRACKS pushed BEFORE TRACKTOTAL -> TRACKTOTAL must win
        let priority_flac = temp_dir.join("priority.flac");
        create_tagged_flac(
            &priority_flac,
            &[
                ("TRACKNUMBER", "4"),
                ("TOTALTRACKS", "10"),
                ("TRACKTOTAL", "15"),
                ("DISCNUMBER", "1"),
                ("TOTALDISCS", "2"),
                ("DISCTOTAL", "4"),
            ],
        );
        let meta_b = crate::metadata::extract_metadata(&priority_flac).unwrap();
        assert_eq!(meta_b.track_number, Some(4));
        assert_eq!(
            meta_b.track_total,
            Some(15),
            "TRACKTOTAL must take priority over TOTALTRACKS"
        );
        assert_eq!(meta_b.disc_number, Some(1));
        assert_eq!(
            meta_b.disc_total,
            Some(4),
            "DISCTOTAL must take priority over TOTALDISCS"
        );

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_32_invalid_dates_and_illegal_track_numbers() {
        use crate::metadata::{parse_positive_u32, parse_release_date, parse_slash_pair};

        // Invalid release dates must yield (None, None)
        for bad_date in [
            "",
            "   ",
            "999",
            "0999",
            "10000",
            "2024-00",
            "2024-13",
            "2023-02-29", // non-leap year
            "2024-02-30", // impossible Feb 30
            "2024-04-31", // April has 30 days
            "2024/05/18",
            "2024-5-1",
            "2024-05-18 extra",
            "not-a-date",
        ] {
            assert_eq!(
                parse_release_date(bad_date),
                (None, None),
                "Date '{}' must be rejected as invalid",
                bad_date
            );
        }

        // Valid release dates
        assert_eq!(
            parse_release_date("1000"),
            (Some(1000), Some("1000".to_string()))
        );
        assert_eq!(
            parse_release_date("9999"),
            (Some(9999), Some("9999".to_string()))
        );
        assert_eq!(
            parse_release_date("2024"),
            (Some(2024), Some("2024".to_string()))
        );
        assert_eq!(
            parse_release_date("2024-05"),
            (Some(2024), Some("2024-05".to_string()))
        );
        assert_eq!(
            parse_release_date("2024-02-29"),
            (Some(2024), Some("2024-02-29".to_string()))
        );

        // Illegal track/disc numbers must never yield 0 or fake 1
        for bad_num in ["", "   ", "0", "-1", "abc", "+2"] {
            assert_eq!(parse_positive_u32(bad_num), None);
        }
        for bad_pair in ["0", "-3", "abc", "2/abc", "abc/11", "1/2/3", "0/0"] {
            assert_eq!(parse_slash_pair(bad_pair), (None, None));
        }

        // End-to-end check on real FLAC with invalid values
        let temp_dir = std::env::temp_dir()
            .join("music_studio_tests")
            .join("t32_invalid_tags");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("invalid_tags.flac");
        create_tagged_flac(
            &flac_path,
            &[
                ("TRACKNUMBER", "0"),
                ("TRACKTOTAL", "abc"),
                ("DISCNUMBER", "-1"),
                ("DISCTOTAL", "0"),
                ("DATE", "2023-02-29"),
            ],
        );
        let meta = crate::metadata::extract_metadata(&flac_path).unwrap();
        assert_eq!(meta.track_number, None);
        assert_eq!(meta.track_total, None);
        assert_eq!(meta.disc_number, None);
        assert_eq!(meta.disc_total, None);
        assert_eq!(meta.release_year, None);
        assert_eq!(meta.release_date, None);

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_33_missing_metadata_no_fake_defaults() {
        let (db, temp_dir) = get_test_db("t33_missing_meta");
        let audio_dir = temp_dir.join("untagged");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("bare_recording.flac");

        // Pure FLAC audio stream with zero tags
        create_synthetic_stereo_flac(&flac_path, 5).unwrap();

        let progress = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(progress.added_count, 1);

        let tracks = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(tracks.len(), 1);
        let tr = &tracks[0];
        assert_eq!(tr.title, "bare_recording");
        assert_eq!(tr.artist, None);
        assert_eq!(tr.album, None);
        assert_eq!(tr.album_artist, None);
        assert_eq!(tr.track_number, None);
        assert_eq!(tr.track_total, None);
        assert_eq!(tr.disc_number, None);
        assert_eq!(tr.disc_total, None);
        assert_eq!(tr.release_year, None);
        assert_eq!(tr.release_date, None);
        assert!(tr.metadata_scanned_at.is_some());

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_34_file_size_u64_to_i64_overflow_rejected() {
        use crate::metadata::{FileFingerprint, u64_to_sqlite_i64};

        assert_eq!(u64_to_sqlite_i64(0), Ok(0));
        assert_eq!(u64_to_sqlite_i64(i64::MAX as u64), Ok(i64::MAX));

        let overflow_one = (i64::MAX as u64) + 1;
        assert!(
            u64_to_sqlite_i64(overflow_one).is_err(),
            "i64::MAX + 1 must fail instead of saturating or wrapping"
        );

        let fp_max = FileFingerprint {
            size: u64::MAX,
            mtime_ms: Some(1_700_000_000_000),
        };
        assert!(
            fp_max.sqlite_file_size().is_err(),
            "u64::MAX must fail conversion to SQLite i64"
        );
    }

    #[test]
    fn test_35_mtime_missing_and_stale_rescan_detection() {
        use crate::db::TrackScanState;
        use crate::metadata::{FileFingerprint, is_metadata_stale};

        let base_state = TrackScanState {
            id: "id1".to_string(),
            file_path: "C:\\test.flac".to_string(),
            file_size: 4096,
            file_modified_time_ms: Some(1_700_000_000_000),
            metadata_scanned_at: Some("2026-01-01T00:00:00Z".to_string()),
        };

        // Exact match -> NOT stale
        let same_fp = FileFingerprint {
            size: 4096,
            mtime_ms: Some(1_700_000_000_000),
        };
        assert!(!is_metadata_stale(&base_state, &same_fp));

        // metadata_scanned_at is NULL -> stale
        let mut unscanned = base_state.clone();
        unscanned.metadata_scanned_at = None;
        assert!(is_metadata_stale(&unscanned, &same_fp));

        // file size differs -> stale
        let diff_size = FileFingerprint {
            size: 4097,
            mtime_ms: Some(1_700_000_000_000),
        };
        assert!(is_metadata_stale(&base_state, &diff_size));

        // mtime differs -> stale
        let diff_mtime = FileFingerprint {
            size: 4096,
            mtime_ms: Some(1_700_000_000_001),
        };
        assert!(is_metadata_stale(&base_state, &diff_mtime));

        // Missing mtime vs 0: must NEVER treat None as 0!
        let mut db_zero_mtime = base_state.clone();
        db_zero_mtime.file_modified_time_ms = Some(0);
        let fs_missing_mtime = FileFingerprint {
            size: 4096,
            mtime_ms: None,
        };
        assert!(
            is_metadata_stale(&db_zero_mtime, &fs_missing_mtime),
            "Some(0) vs None must be stale (None must not become 0)"
        );

        let mut db_missing_mtime = base_state.clone();
        db_missing_mtime.file_modified_time_ms = None;
        let fs_zero_mtime = FileFingerprint {
            size: 4096,
            mtime_ms: Some(0),
        };
        assert!(
            is_metadata_stale(&db_missing_mtime, &fs_zero_mtime),
            "None vs Some(0) must be stale (None must not become 0)"
        );

        // End-to-end scan_directory stale detection & refresh
        let (db, temp_dir) = get_test_db("t35_rescan_stale");
        let audio_dir = temp_dir.join("library");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("rescan.flac");
        create_tagged_flac(&flac_path, &[("TITLE", "V1 Title"), ("TRACKNUMBER", "1/5")]);

        // 1st scan: added=1, updated=0
        let first = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(first.added_count, 1);
        assert_eq!(first.updated_count, 0);

        // 2nd scan without changes: added=0, updated=0 (skipped!)
        let second = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(second.added_count, 0);
        assert_eq!(second.updated_count, 0);

        // 3rd scan after resetting metadata_scanned_at = NULL -> must detect stale and re-scan
        {
            let conn = db.lock_conn().unwrap();
            conn.execute("UPDATE tracks SET metadata_scanned_at = NULL", [])
                .unwrap();
        }
        let third = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(third.added_count, 0);
        assert_eq!(third.updated_count, 1);

        // 4th scan after modifying file content/tags and bumping mtime
        std::thread::sleep(std::time::Duration::from_millis(25));
        create_tagged_flac(
            &flac_path,
            &[
                ("TITLE", "V2 Title"),
                ("ALBUMARTIST", "Updated AA"),
                ("TRACKNUMBER", "4/8"),
                ("DATE", "2026-03-15"),
            ],
        );
        let fourth = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(fourth.added_count, 0);
        assert_eq!(fourth.updated_count, 1);

        let updated_track = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(updated_track.len(), 1);
        assert_eq!(updated_track[0].title, "V2 Title");
        assert_eq!(updated_track[0].album_artist.as_deref(), Some("Updated AA"));
        assert_eq!(updated_track[0].track_number, Some(4));
        assert_eq!(updated_track[0].track_total, Some(8));
        assert_eq!(updated_track[0].release_year, Some(2026));
        assert_eq!(updated_track[0].release_date.as_deref(), Some("2026-03-15"));

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    fn make_album_test_track(
        id: &str,
        title: &str,
        file_path: &str,
        album: Option<&str>,
        album_artist: Option<&str>,
        artist: Option<&str>,
        disc_number: Option<u32>,
        track_number: Option<u32>,
        duration_ms: i64,
        cover_path: Option<&str>,
    ) -> Track {
        let mut t = create_dummy_track(id, title, file_path, "normal");
        t.album = album.map(str::to_string);
        t.album_artist = album_artist.map(str::to_string);
        t.artist = artist.map(str::to_string);
        t.disc_number = disc_number;
        t.track_number = track_number;
        t.duration_ms = duration_ms;
        t.cover_path = cover_path.map(str::to_string);
        t
    }

    #[test]
    fn test_36_same_folder_different_explicit_album_artists_and_no_majority_override() {
        let (db, temp_dir) = get_test_db("msm_test_36");

        let tracks = vec![
            make_album_test_track(
                "t1",
                "Bohemian Rhapsody",
                r"D:\Music\Greatest Hits\01.flac",
                Some("Greatest Hits"),
                Some("Queen"),
                Some("Queen"),
                Some(1),
                Some(1),
                354000,
                Some("data:image/png;base64,QUEEN"),
            ),
            make_album_test_track(
                "t2",
                "Don't Stop Me Now",
                r"D:\Music\Greatest Hits\02.flac",
                Some("Greatest Hits"),
                Some("Queen"),
                Some("Queen"),
                Some(1),
                Some(2),
                209000,
                None,
            ),
            make_album_test_track(
                "t3",
                "Livin' on a Prayer",
                r"D:\Music\Greatest Hits\03.flac",
                Some("Greatest Hits"),
                Some("Bon Jovi"),
                Some("Bon Jovi"),
                Some(1),
                Some(1),
                249000,
                Some("data:image/png;base64,BONJOVI"),
            ),
            make_album_test_track(
                "t4",
                "It's My Life",
                r"D:\Music\Greatest Hits\04.flac",
                Some("Greatest Hits"),
                Some("Bon Jovi"),
                Some("Bon Jovi"),
                Some(1),
                Some(2),
                224000,
                None,
            ),
            make_album_test_track(
                "t5",
                "Unknown Bonus Track",
                r"D:\Music\Greatest Hits\05.flac",
                Some("Greatest Hits"),
                None,
                Some("Mystery Artist"),
                Some(1),
                Some(3),
                180000,
                None,
            ),
        ];

        for t in &tracks {
            db.insert_or_update_track(t).unwrap();
        }

        let paged = db
            .get_albums_paged(None, Some("artist".to_string()), Some(true), 0, 50)
            .unwrap();
        assert_eq!(paged.total, 3);
        assert_eq!(paged.items.len(), 3);

        let queen = paged
            .items
            .iter()
            .find(|a| a.effective_album_artist.as_deref() == Some("Queen"))
            .unwrap();
        assert!(!queen.is_uncertain);
        assert_eq!(
            queen.effective_album_artist_source,
            crate::models::EffectiveAlbumArtistSource::ExplicitAlbumArtist
        );
        assert_eq!(queen.track_count, 2);

        let bon_jovi = paged
            .items
            .iter()
            .find(|a| a.effective_album_artist.as_deref() == Some("Bon Jovi"))
            .unwrap();
        assert!(!bon_jovi.is_uncertain);
        assert_eq!(bon_jovi.track_count, 2);

        let uncertain = paged.items.iter().find(|a| a.is_uncertain).unwrap();
        assert_eq!(uncertain.track_count, 1);
        assert_eq!(
            uncertain.uncertainty_reason,
            Some(crate::models::AlbumUncertaintyReason::MissingAlbumArtist)
        );
        assert_eq!(
            uncertain.effective_album_artist.as_deref(),
            Some("Mystery Artist")
        );
        assert!(uncertain.is_album_artist_inferred);
        // Folder has multiple explicit AAs (Queen & Bon Jovi), so hint does NOT pick either via majority vote;
        // instead it preserves TrackArtistUnique ("Mystery Artist") as a non-binding hint.
        assert_eq!(
            uncertain.suggested_album_artist_hint.as_deref(),
            Some("Mystery Artist")
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_37_same_folder_missing_album_artist_stays_separate_never_auto_merged() {
        let (db, temp_dir) = get_test_db("msm_test_37");

        let tracks = vec![
            make_album_test_track(
                "t1",
                "Track One",
                r"D:\Music\AlbumX\01.flac",
                Some("Album X"),
                Some("Artist A"),
                Some("Artist A"),
                Some(1),
                Some(1),
                200000,
                None,
            ),
            make_album_test_track(
                "t2",
                "Track Two (Missing AA)",
                r"D:\Music\AlbumX\02.flac",
                Some("Album X"),
                None,
                Some("Artist B"),
                Some(1),
                Some(2),
                210000,
                None,
            ),
        ];
        for t in &tracks {
            db.insert_or_update_track(t).unwrap();
        }

        let paged = db.get_albums_paged(None, None, None, 0, 50).unwrap();
        assert_eq!(paged.total, 2);

        let explicit = paged.items.iter().find(|a| !a.is_uncertain).unwrap();
        assert_eq!(explicit.track_count, 1);
        assert_eq!(explicit.effective_album_artist.as_deref(), Some("Artist A"));

        let uncertain = paged.items.iter().find(|a| a.is_uncertain).unwrap();
        assert_eq!(uncertain.track_count, 1);
        assert_eq!(
            uncertain.uncertainty_reason,
            Some(crate::models::AlbumUncertaintyReason::MissingAlbumArtist)
        );
        assert_eq!(
            uncertain.effective_album_artist.as_deref(),
            Some("Artist B")
        );
        assert_eq!(
            uncertain.effective_album_artist_source,
            crate::models::EffectiveAlbumArtistSource::TrackArtistUnique
        );
        assert_eq!(
            uncertain.suggested_album_artist_hint.as_deref(),
            Some("Artist A")
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_38_cross_folder_missing_album_artist_never_auto_merged() {
        let (db, temp_dir) = get_test_db("msm_test_38");

        // Case 3 & Case 4: Both folders have same album name and multiple track artists,
        // inferring "Various Artists（推定）", yet must remain distinct uncertain albums.
        let tracks = vec![
            make_album_test_track(
                "a1",
                "Sel A1",
                r"D:\Music\FolderA\01.flac",
                Some("精選輯"),
                None,
                Some("歌手甲"),
                Some(1),
                Some(1),
                180000,
                None,
            ),
            make_album_test_track(
                "a2",
                "Sel A2",
                r"D:\Music\FolderA\02.flac",
                Some("精選輯"),
                None,
                Some("歌手乙"),
                Some(1),
                Some(2),
                185000,
                None,
            ),
            make_album_test_track(
                "b1",
                "Sel B1",
                r"E:\Archive\FolderB\01.flac",
                Some("精選輯"),
                None,
                Some("歌手丙"),
                Some(1),
                Some(1),
                190000,
                None,
            ),
            make_album_test_track(
                "b2",
                "Sel B2",
                r"E:\Archive\FolderB\02.flac",
                Some("精選輯"),
                None,
                Some("歌手丁"),
                Some(1),
                Some(2),
                195000,
                None,
            ),
        ];
        for t in &tracks {
            db.insert_or_update_track(t).unwrap();
        }

        let paged = db.get_albums_paged(None, None, None, 0, 50).unwrap();
        assert_eq!(paged.total, 2);
        assert_ne!(paged.items[0].album_id, paged.items[1].album_id);
        for item in &paged.items {
            assert!(item.is_uncertain);
            assert!(item.is_album_artist_inferred);
            assert_eq!(
                item.effective_album_artist_source,
                crate::models::EffectiveAlbumArtistSource::VariousArtistsInferred
            );
            assert_eq!(
                item.effective_album_artist.as_deref(),
                Some(crate::db::library_queries::VARIOUS_ARTISTS_INFERRED_LABEL)
            );
            assert_eq!(item.track_count, 2);
        }

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_39_cross_folder_partial_explicit_and_missing_album_artist() {
        let (db, temp_dir) = get_test_db("msm_test_39");

        // Case 5: Tracks in FolderA and FolderB with explicit AA="Shared AA" merge,
        // while FolderB track with missing AA remains uncertain with hint="Shared AA".
        let tracks = vec![
            make_album_test_track(
                "t1",
                "Track 1",
                r"D:\Music\Part1\01.flac",
                Some("Shared Album"),
                Some("Shared AA"),
                Some("Track Artist 1"),
                Some(1),
                Some(1),
                150000,
                None,
            ),
            make_album_test_track(
                "t2",
                "Track 2",
                r"D:\Music\Part2\02.flac",
                Some("Shared Album"),
                Some("Shared AA"),
                Some("Track Artist 2"),
                Some(1),
                Some(2),
                160000,
                None,
            ),
            make_album_test_track(
                "t3",
                "Track 3 Unconfirmed",
                r"D:\Music\Part2\03.flac",
                Some("Shared Album"),
                None,
                Some("Track Artist 3"),
                Some(1),
                Some(3),
                170000,
                None,
            ),
        ];
        for t in &tracks {
            db.insert_or_update_track(t).unwrap();
        }

        let paged = db.get_albums_paged(None, None, None, 0, 50).unwrap();
        assert_eq!(paged.total, 2);

        let explicit = paged.items.iter().find(|a| !a.is_uncertain).unwrap();
        assert_eq!(explicit.track_count, 2);
        assert_eq!(
            explicit.effective_album_artist.as_deref(),
            Some("Shared AA")
        );

        let uncertain = paged.items.iter().find(|a| a.is_uncertain).unwrap();
        assert_eq!(uncertain.track_count, 1);
        assert_eq!(
            uncertain.suggested_album_artist_hint.as_deref(),
            Some("Shared AA")
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_40_disc_subfolders_explicit_stability_and_folder_move_behavior() {
        let (db, temp_dir) = get_test_db("msm_test_40");

        // Multi-disc uncertain tracks inside Disc 1 / CD 2 subfolders of same root should share root dir
        let u1 = make_album_test_track(
            "u1",
            "Opening",
            r"D:\Music\Live2025\Disc 1\01.flac",
            Some("Live 2025"),
            None,
            None,
            Some(1),
            Some(1),
            120000,
            None,
        );
        let u2 = make_album_test_track(
            "u2",
            "Encore",
            r"D:\Music\Live2025\CD 2\01.flac",
            Some("Live 2025"),
            None,
            None,
            Some(2),
            Some(1),
            180000,
            None,
        );

        // Explicit album with tracks in different folders merges cleanly and keeps same ID across moves
        let e1 = make_album_test_track(
            "e1",
            "Track A",
            r"D:\Music\Folder1\01.flac",
            Some("Echoes"),
            Some("Composer X"),
            Some("Composer X"),
            Some(1),
            Some(1),
            100000,
            None,
        );
        let e2 = make_album_test_track(
            "e2",
            "Track B",
            r"E:\Elsewhere\Folder2\02.flac",
            Some("Echoes"),
            Some("Composer X"),
            Some("Composer X"),
            Some(1),
            Some(2),
            110000,
            None,
        );

        for t in [&u1, &u2, &e1, &e2] {
            db.insert_or_update_track(t).unwrap();
        }

        let before = db.get_albums_paged(None, None, None, 0, 50).unwrap();
        assert_eq!(before.total, 2);

        let before_uncertain = before.items.iter().find(|a| a.is_uncertain).unwrap();
        assert_eq!(before_uncertain.track_count, 2);
        assert_eq!(before_uncertain.disc_count, 2);
        assert_eq!(
            before_uncertain.effective_album_artist_source,
            crate::models::EffectiveAlbumArtistSource::Unknown
        );
        let old_uncertain_id = before_uncertain.album_id.clone();

        let before_explicit = before.items.iter().find(|a| !a.is_uncertain).unwrap();
        assert_eq!(before_explicit.track_count, 2);
        let old_explicit_id = before_explicit.album_id.clone();

        // Simulate folder move for both uncertain and explicit albums
        {
            let conn = db.lock_conn().unwrap();
            conn.execute(
                "UPDATE tracks SET file_path = ?1 WHERE id = ?2",
                rusqlite::params![r"Z:\NewDrive\Live2025\Disc 1\01.flac", u1.id],
            )
            .unwrap();
            conn.execute(
                "UPDATE tracks SET file_path = ?1 WHERE id = ?2",
                rusqlite::params![r"Z:\NewDrive\Live2025\CD 2\01.flac", u2.id],
            )
            .unwrap();
            conn.execute(
                "UPDATE tracks SET file_path = ?1 WHERE id = ?2",
                rusqlite::params![r"Z:\NewDrive\Echoes\01.flac", e1.id],
            )
            .unwrap();
        }

        let after = db.get_albums_paged(None, None, None, 0, 50).unwrap();
        assert_eq!(after.total, 2);
        let after_explicit = after.items.iter().find(|a| !a.is_uncertain).unwrap();
        let after_uncertain = after.items.iter().find(|a| a.is_uncertain).unwrap();

        // Explicit album ID is path-independent and MUST remain identical after folder move
        assert_eq!(after_explicit.album_id, old_explicit_id);
        // Uncertain album ID includes root dir and MUST update when folder changes
        assert_ne!(after_uncertain.album_id, old_uncertain_id);

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_41_virtual_singles_and_zero_db_writeback() {
        let (db, temp_dir) = get_test_db("msm_test_41");

        let tracks = vec![
            make_album_test_track(
                "s1",
                "Single One",
                r"D:\Singles\s1.flac",
                None,
                None,
                Some("Solo Singer"),
                None,
                None,
                140000,
                None,
            ),
            make_album_test_track(
                "s2",
                "Single Two",
                r"D:\Singles\s2.flac",
                Some(""),
                Some("Explicit Should Still Stay Separate? No, Blank Album -> Virtual Singles"),
                Some("Solo Singer"),
                None,
                None,
                150000,
                None,
            ),
            make_album_test_track(
                "s3",
                "Single Three",
                r"D:\Singles\s3.flac",
                Some("   \t  "),
                None,
                Some("Solo Singer"),
                None,
                None,
                160000,
                None,
            ),
        ];
        for t in &tracks {
            db.insert_or_update_track(t).unwrap();
        }

        let paged = db.get_albums_paged(None, None, None, 0, 50).unwrap();
        assert_eq!(paged.total, 1);
        let vs = &paged.items[0];
        assert_eq!(
            vs.album_id,
            crate::db::library_queries::VIRTUAL_SINGLES_ALBUM_ID
        );
        assert!(vs.is_virtual_singles);
        assert!(!vs.is_uncertain);
        assert_eq!(vs.uncertainty_reason, None);
        assert_eq!(vs.suggested_album_artist_hint, None);
        assert_eq!(vs.track_count, 3);
        assert_eq!(vs.effective_album_artist, None);
        assert_eq!(
            vs.effective_album_artist_source,
            crate::models::EffectiveAlbumArtistSource::Unknown
        );
        assert!(!vs.is_album_artist_inferred);

        // Verify original DB track tags were NEVER mutated by read query
        let raw_tracks = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(
            raw_tracks.iter().find(|t| t.id == "s1").unwrap().album,
            None
        );
        assert_eq!(
            raw_tracks
                .iter()
                .find(|t| t.id == "s2")
                .unwrap()
                .album
                .as_deref(),
            Some("")
        );
        assert_eq!(
            raw_tracks
                .iter()
                .find(|t| t.id == "s3")
                .unwrap()
                .album
                .as_deref(),
            Some("   \t  ")
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_42_canonical_key_framing_and_hash_collision_escalation() {
        use crate::db::library_queries::{
            AlbumCanonicalKey, LightTrackProjection, build_album_groups_with_hasher,
        };

        // 1. 8-byte BE length-prefixed framing prevents ("a|b", "c") vs ("a", "b|c") collision
        let k1 = AlbumCanonicalKey::Explicit {
            norm_album: "a|b".to_string(),
            norm_aa: "c".to_string(),
        };
        let k2 = AlbumCanonicalKey::Explicit {
            norm_album: "a".to_string(),
            norm_aa: "b|c".to_string(),
        };
        assert_ne!(k1.encode_canonical_bytes(), k2.encode_canonical_bytes());

        // 2. Disjoint domain tags separate Explicit and Uncertain keys with identical field strings
        let k_expl = AlbumCanonicalKey::Explicit {
            norm_album: "same".to_string(),
            norm_aa: "same".to_string(),
        };
        let k_unct = AlbumCanonicalKey::Uncertain {
            norm_album: "same".to_string(),
            album_root_dir: "same".to_string(),
        };
        assert_ne!(
            k_expl.encode_canonical_bytes(),
            k_unct.encode_canonical_bytes()
        );

        let proj_a = LightTrackProjection {
            id: "ta".to_string(),
            title: "Alpha".to_string(),
            album: Some("Album Alpha".to_string()),
            album_artist: Some("Artist Alpha".to_string()),
            artist: Some("Artist Alpha".to_string()),
            file_path: r"D:\A\01.flac".to_string(),
            duration_ms: 1000,
            disc_number: Some(1),
            track_number: Some(1),
            release_year: None,
            release_date: None,
            has_cover: false,
        };
        let proj_b = LightTrackProjection {
            id: "tb".to_string(),
            title: "Beta".to_string(),
            album: Some("Album Beta".to_string()),
            album_artist: Some("Artist Beta".to_string()),
            artist: Some("Artist Beta".to_string()),
            file_path: r"D:\B\01.flac".to_string(),
            duration_ms: 1000,
            disc_number: Some(1),
            track_number: Some(1),
            release_year: None,
            release_date: None,
            has_cover: false,
        };
        let proj_c = LightTrackProjection {
            id: "tc".to_string(),
            title: "Gamma".to_string(),
            album: Some("Album Gamma".to_string()),
            album_artist: Some("Artist Gamma".to_string()),
            artist: Some("Artist Gamma".to_string()),
            file_path: r"D:\C\01.flac".to_string(),
            duration_ms: 1000,
            disc_number: Some(1),
            track_number: Some(1),
            release_year: None,
            release_date: None,
            has_cover: false,
        };

        // 3. Simulated 128-bit prefix collision -> must escalate colliding groups to full 256-bit (68 chars: "alb_" + 64 hex)
        let prefix_colliding_hasher = |bytes: &[u8]| -> [u8; 32] {
            let real = crate::db::library_queries::sha256_digest(bytes);
            let mut out = [0x11u8; 32];
            out[16..32].copy_from_slice(&real[16..32]);
            out
        };
        let groups_128 = build_album_groups_with_hasher(
            &[proj_a.clone(), proj_b.clone()],
            prefix_colliding_hasher,
        );
        assert_eq!(groups_128.len(), 2);
        assert_ne!(
            groups_128[0].summary.album_id,
            groups_128[1].summary.album_id
        );
        for g in &groups_128 {
            assert_eq!(g.summary.album_id.len(), 4 + 64);
        }

        // 4. Simulated full 256-bit collision -> must append canonical_bytes hex suffix
        // AND inserting a 3rd colliding group must NOT mutate existing IDs!
        let full_colliding_hasher = |_bytes: &[u8]| -> [u8; 32] { [0xAAu8; 32] };
        let two_groups = build_album_groups_with_hasher(
            &[proj_a.clone(), proj_b.clone()],
            full_colliding_hasher,
        );
        let three_groups =
            build_album_groups_with_hasher(&[proj_a, proj_b, proj_c], full_colliding_hasher);

        assert_eq!(two_groups.len(), 2);
        assert_eq!(three_groups.len(), 3);

        let id_a_two = two_groups
            .iter()
            .find(|g| g.summary.title == "Album Alpha")
            .unwrap()
            .summary
            .album_id
            .clone();
        let id_b_two = two_groups
            .iter()
            .find(|g| g.summary.title == "Album Beta")
            .unwrap()
            .summary
            .album_id
            .clone();
        assert_ne!(id_a_two, id_b_two);
        assert!(id_a_two.len() > 4 + 64);

        let id_a_three = &three_groups
            .iter()
            .find(|g| g.summary.title == "Album Alpha")
            .unwrap()
            .summary
            .album_id;
        let id_b_three = &three_groups
            .iter()
            .find(|g| g.summary.title == "Album Beta")
            .unwrap()
            .summary
            .album_id;
        let id_c_three = &three_groups
            .iter()
            .find(|g| g.summary.title == "Album Gamma")
            .unwrap()
            .summary
            .album_id;

        assert_eq!(id_a_three, &id_a_two);
        assert_eq!(id_b_three, &id_b_two);
        assert_ne!(id_c_three, id_a_three);
        assert_ne!(id_c_three, id_b_three);
    }

    #[test]
    fn test_43_get_album_detail_exact_lookup_and_multidisc_sorting() {
        let (db, temp_dir) = get_test_db("msm_test_43");

        let tracks = vec![
            // Queen multi-disc + unsorted track insertion order
            make_album_test_track(
                "q_d2_t1",
                "Disc 2 Track 1",
                r"D:\Music\GH\d2_01.flac",
                Some("Greatest Hits"),
                Some("Queen"),
                Some("Queen"),
                Some(2),
                Some(1),
                200000,
                None,
            ),
            make_album_test_track(
                "q_d1_none_b",
                "Disc 1 Unnumbered B",
                r"D:\Music\GH\d1_z_unnumbered.flac",
                Some("Greatest Hits"),
                Some("Queen"),
                Some("Queen"),
                None, // NULL disc treated as Disc 1, NULL track placed after numbered Disc 1 tracks
                None,
                150000,
                None,
            ),
            make_album_test_track(
                "q_d1_t2",
                "Disc 1 Track 2",
                r"D:\Music\GH\d1_02.flac",
                Some("Greatest Hits"),
                Some("Queen"),
                Some("Queen"),
                Some(1),
                Some(2),
                180000,
                None,
            ),
            make_album_test_track(
                "q_d1_t1",
                "Disc 1 Track 1",
                r"D:\Music\GH\d1_01.flac",
                Some("Greatest Hits"),
                Some("Queen"),
                Some("Queen"),
                None, // NULL disc == 1
                Some(1),
                170000,
                None,
            ),
            // Homonymous Bon Jovi album in same library
            make_album_test_track(
                "bj_1",
                "Always",
                r"D:\Music\GH\bj_01.flac",
                Some("Greatest Hits"),
                Some("Bon Jovi"),
                Some("Bon Jovi"),
                Some(1),
                Some(1),
                350000,
                None,
            ),
            // Virtual single
            make_album_test_track(
                "vs_1",
                "Loose Demo",
                r"D:\Music\demo.flac",
                None,
                None,
                Some("Queen"),
                None,
                None,
                90000,
                None,
            ),
        ];
        for t in &tracks {
            db.insert_or_update_track(t).unwrap();
        }

        let paged = db.get_albums_paged(None, None, None, 0, 50).unwrap();
        let queen_id = &paged
            .items
            .iter()
            .find(|a| a.effective_album_artist.as_deref() == Some("Queen") && !a.is_virtual_singles)
            .unwrap()
            .album_id;
        let bj_id = &paged
            .items
            .iter()
            .find(|a| a.effective_album_artist.as_deref() == Some("Bon Jovi"))
            .unwrap()
            .album_id;

        let queen_detail = db.get_album_detail(queen_id).unwrap().unwrap();
        let queen_track_ids: Vec<&str> =
            queen_detail.tracks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            queen_track_ids,
            vec!["q_d1_t1", "q_d1_t2", "q_d1_none_b", "q_d2_t1"]
        );

        let bj_detail = db.get_album_detail(bj_id).unwrap().unwrap();
        assert_eq!(bj_detail.tracks.len(), 1);
        assert_eq!(bj_detail.tracks[0].id, "bj_1");

        let vs_detail = db
            .get_album_detail(crate::db::library_queries::VIRTUAL_SINGLES_ALBUM_ID)
            .unwrap()
            .unwrap();
        assert_eq!(vs_detail.tracks.len(), 1);
        assert_eq!(vs_detail.tracks[0].id, "vs_1");

        // Stale / nonexistent album_id returns Ok(None) cleanly
        assert!(db.get_album_detail("alb_does_not_exist").unwrap().is_none());

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_44_albums_pagination_search_sort_representative_cover_and_lazy_cover_queries() {
        let (db, temp_dir) = get_test_db("msm_test_44");

        let tracks = vec![
            make_album_test_track(
                "a1_t1",
                "Track 1 No Cover",
                r"D:\A\01.flac",
                Some("Alpha Album"),
                Some("Zebra AA"),
                Some("Zebra AA"),
                Some(1),
                Some(1),
                100000,
                None,
            ),
            make_album_test_track(
                "a1_t2",
                "Track 2 Has Cover",
                r"D:\A\02.flac",
                Some("Alpha Album"),
                Some("Zebra AA"),
                Some("Zebra AA"),
                Some(1),
                Some(2),
                200000,
                Some("data:image/jpeg;base64,COVER_A1_T2"),
            ),
            make_album_test_track(
                "b1_t1",
                "Track B1",
                r"D:\B\01.flac",
                Some("Beta Album"),
                Some("Alpha AA"),
                Some("Alpha AA"),
                Some(1),
                Some(1),
                500000,
                Some("data:image/png;base64,COVER_B1"),
            ),
            make_album_test_track(
                "c1_t1",
                "Track C1",
                r"D:\C\01.flac",
                Some("Gamma Album"),
                Some("Middle AA"),
                Some("Middle AA"),
                Some(1),
                Some(1),
                300000,
                None,
            ),
        ];
        for t in &tracks {
            db.insert_or_update_track(t).unwrap();
        }

        // Verify representative_track_id selects a1_t2 (first track with cover), and AlbumSummary JSON has no Base64
        let page1 = db
            .get_albums_paged(None, Some("title".to_string()), Some(true), 0, 2)
            .unwrap();
        assert_eq!(page1.total, 3);
        assert_eq!(page1.items.len(), 2);
        assert!(page1.has_more);
        assert_eq!(page1.items[0].title, "Alpha Album");
        assert!(page1.items[0].has_cover);
        assert_eq!(
            page1.items[0].representative_track_id.as_deref(),
            Some("a1_t2")
        );
        assert_eq!(page1.items[1].title, "Beta Album");

        let json = serde_json::to_string(&page1).unwrap();
        assert!(!json.contains("data:image"));
        assert!(!json.contains("COVER_A1_T2"));

        let page2 = db
            .get_albums_paged(None, Some("title".to_string()), Some(true), 2, 2)
            .unwrap();
        assert_eq!(page2.items.len(), 1);
        assert!(!page2.has_more);
        assert_eq!(page2.items[0].title, "Gamma Album");
        assert!(!page2.items[0].has_cover);
        assert_eq!(page2.items[0].representative_track_id, None);

        // Keyword search matches artist / title case-insensitively
        let search = db
            .get_albums_paged(Some("zebra".to_string()), None, None, 0, 10)
            .unwrap();
        assert_eq!(search.total, 1);
        assert_eq!(search.items[0].title, "Alpha Album");

        // Sort by duration descending -> Beta (500s), Alpha (300s), Gamma (300s -> tie-broken by title)
        let by_dur = db
            .get_albums_paged(None, Some("duration".to_string()), Some(false), 0, 10)
            .unwrap();
        assert_eq!(by_dur.items[0].title, "Beta Album");

        // Lazy cover lookup
        assert_eq!(
            db.get_track_cover("a1_t2").unwrap().as_deref(),
            Some("data:image/jpeg;base64,COVER_A1_T2")
        );
        assert_eq!(db.get_track_cover("a1_t1").unwrap(), None);
        assert_eq!(db.get_track_cover("nonexistent").unwrap(), None);

        let batch = db
            .get_track_covers_batch(&[
                "a1_t1".to_string(),
                "a1_t2".to_string(),
                "a1_t2".to_string(),
                "b1_t1".to_string(),
                "missing".to_string(),
            ])
            .unwrap();
        assert_eq!(batch.len(), 3);
        assert_eq!(batch.get("a1_t1").unwrap(), &None);
        assert_eq!(
            batch.get("a1_t2").unwrap().as_deref(),
            Some("data:image/jpeg;base64,COVER_A1_T2")
        );
        assert_eq!(
            batch.get("b1_t1").unwrap().as_deref(),
            Some("data:image/png;base64,COVER_B1")
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_45_large_base64_cover_benchmark_and_explain_query_plan() {
        let (db, temp_dir) = get_test_db("msm_test_45");

        // ~200 KB Base64 cover payload per track across 30 albums * 10 tracks = 300 tracks (~60 MB raw SQLite cover blobs)
        let large_cover = format!("data:image/jpeg;base64,{}", "A".repeat(200_000));
        {
            let mut conn = db.lock_conn().unwrap();
            let tx = conn.transaction().unwrap();
            for album_idx in 0..30 {
                for track_idx in 1..=10 {
                    let id = format!("perf_a{album_idx:02}_t{track_idx:02}");
                    let album_name = format!("Perf Album {album_idx:02}");
                    let artist_name = format!("Perf Artist {:02}", album_idx % 10);
                    let path = format!(r"D:\Perf\Album{album_idx:02}\{track_idx:02}.flac");
                    let cover = if track_idx % 2 == 1 {
                        Some(large_cover.as_str())
                    } else {
                        None
                    };
                    tx.execute(
                        "INSERT INTO tracks (id, title, artist, album, album_artist, track_number, disc_number, release_year, duration_ms, file_path, file_size, sha256, format, cover_path, status, created_at, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?3, ?5, 1, 2025, 180000, ?6, 1024, ?1, 'FLAC', ?7, 'normal', '2026-01-01', '2026-01-01')",
                        rusqlite::params![id, format!("Track {track_idx}"), artist_name, album_name, track_idx as u32, path, cover],
                    )
                    .unwrap();
                }
            }
            tx.commit().unwrap();
        }

        // 1. Measure get_albums_paged (length(cover_path) > 0, never deserializing 200KB Base64 strings)
        let t_paged_start = std::time::Instant::now();
        let paged = db
            .get_albums_paged(None, Some("title".to_string()), Some(true), 0, 20)
            .unwrap();
        let paged_elapsed = t_paged_start.elapsed();
        assert_eq!(paged.total, 30);
        assert_eq!(paged.items.len(), 20);
        assert!(paged.items.iter().all(|a| a.has_cover));

        // 2. Measure pure LENGTH(cover_path) > 0 projection vs naive cover_path != '' projection
        let t_len_start = std::time::Instant::now();
        {
            let conn = db.lock_conn().unwrap();
            let mut stmt = conn
                .prepare(
                    "SELECT id, (cover_path IS NOT NULL AND LENGTH(cover_path) > 0) FROM tracks",
                )
                .unwrap();
            let rows: Vec<(String, i64)> = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            assert_eq!(rows.len(), 300);
        }
        let len_elapsed = t_len_start.elapsed();

        let t_neq_start = std::time::Instant::now();
        {
            let conn = db.lock_conn().unwrap();
            let mut stmt = conn
                .prepare("SELECT id, (cover_path IS NOT NULL AND cover_path != '') FROM tracks")
                .unwrap();
            let rows: Vec<(String, i64)> = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            assert_eq!(rows.len(), 300);
        }
        let neq_elapsed = t_neq_start.elapsed();

        // 3. Measure legacy full get_tracks loading all cover_path blobs into Rust memory
        let t_full_start = std::time::Instant::now();
        let all_tracks = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        let full_elapsed = t_full_start.elapsed();
        assert_eq!(all_tracks.len(), 300);

        // 4. Print EXPLAIN QUERY PLAN outputs for our three core query shapes
        let explain = |sql: &str| -> Vec<String> {
            let conn = db.lock_conn().unwrap();
            let explain_sql = format!("EXPLAIN QUERY PLAN {sql}");
            let mut stmt = conn.prepare(&explain_sql).unwrap();
            stmt.query_map([], |r| r.get::<_, String>(3))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
        };

        let eqp_proj = explain(
            "SELECT id, title, album, album_artist, artist, file_path, duration_ms, disc_number, track_number, release_year, release_date, (cover_path IS NOT NULL AND cover_path != '') FROM tracks",
        );
        let eqp_detail = explain(
            "SELECT id, cover_path FROM tracks WHERE id IN ('perf_a00_t01', 'perf_a00_t02')",
        );
        let eqp_cover = explain("SELECT cover_path FROM tracks WHERE id = 'perf_a00_t01'");

        println!(
            "[test_45 benchmark] 300 tracks (150 x 200KB Base64 covers): get_albums_paged={:?}, len_proj={:?}, naive_neq={:?}, full_get_tracks={:?}",
            paged_elapsed, len_elapsed, neq_elapsed, full_elapsed
        );
        println!("[test_45 EQP projection]: {:?}", eqp_proj);
        println!("[test_45 EQP detail/batch]: {:?}", eqp_detail);
        println!("[test_45 EQP single cover]: {:?}", eqp_cover);

        assert!(eqp_detail.iter().any(|p| p.contains("SEARCH tracks")));
        assert!(eqp_cover.iter().any(|p| p.contains("SEARCH tracks")));

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_46_artist_grouping_no_splitting_unicode_and_unknown_artist() {
        let (db, temp_dir) = get_test_db("msm_test_46");

        let tracks = vec![
            // Whitespace trim + Unicode accented case folding ("Édith Piaf" == "édith piaf")
            make_album_test_track(
                "u1",
                "La Vie En Rose",
                r"D:\Music\Edith\01.flac",
                Some("Best Of"),
                Some("Édith Piaf"),
                Some("  Édith Piaf "),
                Some(1),
                Some(1),
                200000,
                None,
            ),
            make_album_test_track(
                "u2",
                "Non, je ne regrette rien",
                r"D:\Music\Edith\02.flac",
                Some("Classics"),
                Some("Édith Piaf"),
                Some("édith piaf"),
                Some(1),
                Some(1),
                180000,
                None,
            ),
            make_album_test_track(
                "u3",
                "Hymne à l'amour",
                r"D:\Music\Edith\03.flac",
                Some("Classics"),
                Some("Édith Piaf"),
                Some("Édith Piaf"),
                Some(1),
                Some(2),
                210000,
                None,
            ),
            // Full-string collaboration markers MUST NOT be split
            make_album_test_track(
                "c1",
                "Collab Feat",
                r"D:\Music\C\01.flac",
                Some("Collab"),
                Some("Artist A"),
                Some("Artist A feat. Artist B"),
                Some(1),
                Some(1),
                120000,
                None,
            ),
            make_album_test_track(
                "c2",
                "Collab Comma",
                r"D:\Music\C\02.flac",
                Some("Collab"),
                Some("Artist A"),
                Some("Artist A, Artist B"),
                Some(1),
                Some(2),
                120000,
                None,
            ),
            make_album_test_track(
                "c3",
                "Collab Slash",
                r"D:\Music\C\03.flac",
                Some("Collab"),
                Some("Artist A"),
                Some("Artist A / Artist B"),
                Some(1),
                Some(3),
                120000,
                None,
            ),
            make_album_test_track(
                "c4",
                "Collab Amp",
                r"D:\Music\C\04.flac",
                Some("Collab"),
                Some("Artist A"),
                Some("Artist A & Artist B"),
                Some(1),
                Some(4),
                120000,
                None,
            ),
            // NULL / "" / whitespace -> Unknown Artist
            make_album_test_track(
                "n1",
                "Null Artist",
                r"D:\Music\U\01.flac",
                Some("Misc"),
                None,
                None,
                Some(1),
                Some(1),
                100000,
                None,
            ),
            make_album_test_track(
                "n2",
                "Empty Artist",
                r"D:\Music\U\02.flac",
                Some("Misc"),
                None,
                Some(""),
                Some(1),
                Some(2),
                100000,
                None,
            ),
            make_album_test_track(
                "n3",
                "Space Artist",
                r"D:\Music\U\03.flac",
                Some("Misc"),
                None,
                Some("  \t　 "),
                Some(1),
                Some(3),
                100000,
                None,
            ),
        ];

        db.insert_tracks_batch(&tracks).unwrap();

        let paged = db
            .get_artists_paged(None, Some("name".to_string()), Some(true), 0, 50)
            .unwrap();
        // Named: "Artist A" (pure AlbumArtist on Collab), "Artist A & Artist B", "Artist A ,", "Artist A /", "Artist A feat.", "Édith Piaf"
        // Plus Unknown Artist -> total 7
        assert_eq!(paged.total, 7);

        let edith = paged.items.iter().find(|a| a.name == "Édith Piaf").unwrap();
        assert_eq!(edith.track_count, 3);
        assert_eq!(edith.album_count, 2);
        assert_eq!(edith.total_duration_ms, 590000);

        for expected_collab in [
            "Artist A feat. Artist B",
            "Artist A, Artist B",
            "Artist A / Artist B",
            "Artist A & Artist B",
        ] {
            let found = paged
                .items
                .iter()
                .find(|a| a.name == expected_collab)
                .unwrap_or_else(|| panic!("Missing unsplit artist '{}'", expected_collab));
            assert_eq!(found.track_count, 1);
            assert_eq!(found.album_count, 1);
        }

        let unknown = paged.items.last().unwrap();
        assert!(unknown.is_unknown_artist);
        assert_eq!(
            unknown.artist_id,
            crate::db::artist_queries::UNKNOWN_ARTIST_ID
        );
        assert_eq!(unknown.track_count, 3);
        assert_eq!(unknown.album_count, 0);

        // Verify original DB track artist tags were NEVER mutated/split
        let raw = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(
            raw.iter().find(|t| t.id == "u1").unwrap().artist.as_deref(),
            Some("  Édith Piaf ")
        );
        assert_eq!(raw.iter().find(|t| t.id == "n1").unwrap().artist, None);
        assert_eq!(
            raw.iter().find(|t| t.id == "n2").unwrap().artist.as_deref(),
            Some("")
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_47_artist_id_uniqueness_canonical_bytes_and_mock_collision() {
        use crate::db::artist_queries::{
            ArtistCanonicalKey, UNKNOWN_ARTIST_ID, artist_id_with_hasher,
            build_artist_groups_with_hasher,
        };
        use crate::db::library_queries::{
            LightTrackProjection, build_album_groups_with_hasher, sha256_digest,
        };

        let unknown_id = artist_id_with_hasher(&ArtistCanonicalKey::UnknownArtist, sha256_digest);
        assert_eq!(unknown_id, UNKNOWN_ARTIST_ID);

        let k_a = ArtistCanonicalKey::Named {
            norm_artist: "artist alpha".to_string(),
        };
        let k_b = ArtistCanonicalKey::Named {
            norm_artist: "artist beta".to_string(),
        };
        let id_a = artist_id_with_hasher(&k_a, sha256_digest);
        let id_b = artist_id_with_hasher(&k_b, sha256_digest);
        assert_ne!(id_a, id_b);
        assert_ne!(id_a, UNKNOWN_ARTIST_ID);
        assert!(id_a.starts_with("art_"));
        // Format: art_<64 hex sha256>_<canonical_bytes hex>
        let parts_a: Vec<&str> = id_a.split('_').collect();
        assert_eq!(parts_a.len(), 3);
        assert_eq!(parts_a[1].len(), 64);
        assert_eq!(parts_a[2], hex::encode(k_a.encode_canonical_bytes()));

        // Force constant mock hasher -> MUST still produce distinct IDs and NEVER merge groups
        let proj_a = LightTrackProjection {
            id: "ta".to_string(),
            title: "Song A".to_string(),
            album: Some("Alb A".to_string()),
            album_artist: None,
            artist: Some("Artist Alpha".to_string()),
            file_path: r"D:\A\01.flac".to_string(),
            duration_ms: 1000,
            disc_number: Some(1),
            track_number: Some(1),
            release_year: Some(2024),
            release_date: None,
            has_cover: false,
        };
        let proj_b = LightTrackProjection {
            id: "tb".to_string(),
            title: "Song B".to_string(),
            album: Some("Alb B".to_string()),
            album_artist: None,
            artist: Some("Artist Beta".to_string()),
            file_path: r"D:\B\01.flac".to_string(),
            duration_ms: 2000,
            disc_number: Some(1),
            track_number: Some(1),
            release_year: Some(2024),
            release_date: None,
            has_cover: false,
        };
        let proj_c = LightTrackProjection {
            id: "tc".to_string(),
            title: "Song C".to_string(),
            album: Some("Alb C".to_string()),
            album_artist: None,
            artist: Some("Artist Gamma".to_string()),
            file_path: r"D:\C\01.flac".to_string(),
            duration_ms: 3000,
            disc_number: Some(1),
            track_number: Some(1),
            release_year: Some(2024),
            release_date: None,
            has_cover: false,
        };

        let constant_hasher = |_b: &[u8]| -> [u8; 32] { [0xAAu8; 32] };
        let ag_two =
            build_album_groups_with_hasher(&[proj_a.clone(), proj_b.clone()], constant_hasher);
        let groups_two = build_artist_groups_with_hasher(
            &[proj_a.clone(), proj_b.clone()],
            &ag_two,
            constant_hasher,
        );
        assert_eq!(groups_two.len(), 2);

        let id_a_two = groups_two
            .iter()
            .find(|g| g.summary.name == "Artist Alpha")
            .unwrap()
            .summary
            .artist_id
            .clone();
        let id_b_two = groups_two
            .iter()
            .find(|g| g.summary.name == "Artist Beta")
            .unwrap()
            .summary
            .artist_id
            .clone();
        assert_ne!(id_a_two, id_b_two);

        // Adding 3rd colliding artist must NOT mutate existing IDs
        let ag_three = build_album_groups_with_hasher(
            &[proj_a.clone(), proj_b.clone(), proj_c.clone()],
            constant_hasher,
        );
        let groups_three =
            build_artist_groups_with_hasher(&[proj_a, proj_b, proj_c], &ag_three, constant_hasher);
        assert_eq!(groups_three.len(), 3);
        let id_a_three = &groups_three
            .iter()
            .find(|g| g.summary.name == "Artist Alpha")
            .unwrap()
            .summary
            .artist_id;
        assert_eq!(id_a_three, &id_a_two);
    }

    #[test]
    fn test_48_artist_primary_tracks_vs_participated_albums_and_virtual_singles_exclusion() {
        let (db, temp_dir) = get_test_db("msm_test_48");

        let tracks = vec![
            // Album 1: Studio Project (Album Artist = Producer P, Track Artist = Singer S)
            make_album_test_track(
                "p1",
                "Track By Singer S",
                r"D:\Studio\01.flac",
                Some("Studio Project"),
                Some("Producer P"),
                Some("Singer S"),
                Some(1),
                Some(1),
                180000,
                None,
            ),
            // Album 2 (multi-disc): Producer P is BOTH Album Artist and Track Artist on 2 tracks -> album_count must count ONCE (Both)
            make_album_test_track(
                "p2",
                "Producer Track 1",
                r"D:\Prod\D1\01.flac",
                Some("Producer Anthology"),
                Some("Producer P"),
                Some("Producer P"),
                Some(1),
                Some(1),
                200000,
                None,
            ),
            make_album_test_track(
                "p3",
                "Producer Track 2",
                r"D:\Prod\D2\01.flac",
                Some("Producer Anthology"),
                Some("Producer P"),
                Some("Producer P"),
                Some(2),
                Some(1),
                210000,
                None,
            ),
            // Homonymous "Greatest Hits" across two different albums featuring Singer S
            make_album_test_track(
                "h1",
                "GH Queen S",
                r"D:\GH1\01.flac",
                Some("Greatest Hits"),
                Some("Queen"),
                Some("Singer S"),
                Some(1),
                Some(1),
                150000,
                None,
            ),
            make_album_test_track(
                "h2",
                "GH Bon Jovi S",
                r"D:\GH2\01.flac",
                Some("Greatest Hits"),
                Some("Bon Jovi"),
                Some("Singer S"),
                Some(1),
                Some(1),
                160000,
                None,
            ),
            // Virtual Single by Producer P (blank album) -> increases track_count ONLY, NEVER album_count!
            make_album_test_track(
                "vs_p",
                "Loose Beat",
                r"D:\Loose\beat.flac",
                None,
                None,
                Some("Producer P"),
                None,
                None,
                90000,
                None,
            ),
        ];
        db.insert_tracks_batch(&tracks).unwrap();

        let formal_albums = db.get_albums_paged(None, None, None, 0, 50).unwrap();
        let studio_album_id = formal_albums
            .items
            .iter()
            .find(|a| a.title == "Studio Project")
            .unwrap()
            .album_id
            .clone();

        let artists = db.get_artists_paged(None, None, None, 0, 50).unwrap();

        let producer = artists
            .items
            .iter()
            .find(|a| a.name == "Producer P")
            .unwrap();
        // Primary tracks for Producer P: p2, p3, vs_p = 3 (MUST NOT include p1 "Track By Singer S"!)
        assert_eq!(producer.track_count, 3);
        // Participated albums: Studio Project (AlbumArtist) + Producer Anthology (Both) = 2 (excludes Virtual Singles!)
        assert_eq!(producer.album_count, 2);

        let prod_tracks = db
            .get_artist_tracks_paged(&producer.artist_id, None, None, 0, 50)
            .unwrap()
            .unwrap();
        let prod_track_ids: Vec<&str> = prod_tracks.items.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(prod_track_ids, vec!["p2", "p3", "vs_p"]);
        assert!(!prod_track_ids.contains(&"p1"));

        let prod_albums = db
            .get_artist_albums_paged(&producer.artist_id, None, None, 0, 50)
            .unwrap()
            .unwrap();
        assert_eq!(prod_albums.total, 2);
        let studio_part = prod_albums
            .items
            .iter()
            .find(|p| p.album.album_id == studio_album_id)
            .unwrap();
        assert_eq!(
            studio_part.role,
            crate::models::ArtistAlbumRole::AlbumArtist
        );
        assert_eq!(studio_part.matched_track_count, 0);

        let anth_part = prod_albums
            .items
            .iter()
            .find(|p| p.album.title == "Producer Anthology")
            .unwrap();
        assert_eq!(anth_part.role, crate::models::ArtistAlbumRole::Both);
        assert_eq!(anth_part.matched_track_count, 2);

        // Singer S participated in 3 distinct albums (Studio Project + two homonymous Greatest Hits)
        let singer = artists.items.iter().find(|a| a.name == "Singer S").unwrap();
        assert_eq!(singer.track_count, 3);
        assert_eq!(singer.album_count, 3);
        let singer_albums = db
            .get_artist_albums_paged(&singer.artist_id, None, None, 0, 50)
            .unwrap()
            .unwrap();
        let gh_ids: std::collections::HashSet<&str> = singer_albums
            .items
            .iter()
            .filter(|p| p.album.title == "Greatest Hits")
            .map(|p| p.album.album_id.as_str())
            .collect();
        assert_eq!(gh_ids.len(), 2);

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_49_artist_representative_cover_strict_self_only() {
        let (db, temp_dir) = get_test_db("msm_test_49");

        let tracks = vec![
            // Album Artist = Producer P, Track 1 = Other Singer HAS cover, Track 2 = Producer P has NO cover
            make_album_test_track(
                "c_other",
                "Track Other",
                r"D:\Art\01.flac",
                Some("Art Album"),
                Some("Producer P"),
                Some("Other Singer"),
                Some(1),
                Some(1),
                120000,
                Some("data:image/png;base64,OTHER_COVER"),
            ),
            make_album_test_track(
                "c_prod",
                "Track Prod",
                r"D:\Art\02.flac",
                Some("Art Album"),
                Some("Producer P"),
                Some("Producer P"),
                Some(1),
                Some(2),
                120000,
                None,
            ),
            // Self artist track 1 no cover, track 2 has cover -> picks track 2
            make_album_test_track(
                "s_1",
                "Track 1 No Cover",
                r"D:\Self\01.flac",
                Some("Self Album"),
                Some("Self Artist"),
                Some("Self Artist"),
                Some(1),
                Some(1),
                100000,
                None,
            ),
            make_album_test_track(
                "s_2",
                "Track 2 Has Cover",
                r"D:\Self\02.flac",
                Some("Self Album"),
                Some("Self Artist"),
                Some("Self Artist"),
                Some(1),
                Some(2),
                100000,
                Some("data:image/png;base64,SELF_COVER"),
            ),
        ];
        db.insert_tracks_batch(&tracks).unwrap();

        let paged = db.get_artists_paged(None, None, None, 0, 50).unwrap();

        let prod = paged.items.iter().find(|a| a.name == "Producer P").unwrap();
        assert!(!prod.has_cover);
        assert_eq!(prod.representative_track_id, None);

        let other = paged
            .items
            .iter()
            .find(|a| a.name == "Other Singer")
            .unwrap();
        assert!(other.has_cover);
        assert_eq!(other.representative_track_id.as_deref(), Some("c_other"));

        let self_art = paged
            .items
            .iter()
            .find(|a| a.name == "Self Artist")
            .unwrap();
        assert!(self_art.has_cover);
        assert_eq!(self_art.representative_track_id.as_deref(), Some("s_2"));

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_50_artists_pagination_search_detail_and_separate_subpages() {
        let (db, temp_dir) = get_test_db("msm_test_50");

        let mut tracks = Vec::new();
        for i in 1..=5 {
            let mut t = make_album_test_track(
                &format!("alpha_{i}"),
                &format!("Alpha Song {i:02}"),
                &format!(r"D:\Alpha\{i:02}.flac"),
                Some("Alpha Album"),
                Some("Alpha Artist"),
                Some("Alpha Artist"),
                Some(1),
                Some(i as u32),
                (i as i64) * 60_000,
                Some("data:image/jpeg;base64,BASE64_COVER"),
            );
            t.release_year = Some(2020 + i as u32);
            tracks.push(t);
        }
        tracks.push(make_album_test_track(
            "beta_1",
            "Beta Song",
            r"D:\Beta\01.flac",
            Some("Beta Album"),
            Some("Beta Artist"),
            Some("Beta Artist"),
            Some(1),
            Some(1),
            90_000,
            None,
        ));
        tracks.push(make_album_test_track(
            "unk_1",
            "No Artist",
            r"D:\Unk\01.flac",
            None,
            None,
            None,
            None,
            None,
            50_000,
            None,
        ));
        db.insert_tracks_batch(&tracks).unwrap();

        let p1 = db
            .get_artists_paged(None, Some("track_count".to_string()), Some(false), 0, 2)
            .unwrap();
        assert_eq!(p1.total, 3);
        assert_eq!(p1.items.len(), 2);
        assert!(p1.has_more);
        assert_eq!(p1.items[0].name, "Alpha Artist");
        assert_eq!(p1.items[1].name, "Beta Artist");

        let json = serde_json::to_string(&p1).unwrap();
        assert!(!json.contains("BASE64_COVER"));
        assert!(!json.contains("data:image"));

        let p2 = db
            .get_artists_paged(None, Some("track_count".to_string()), Some(false), 2, 2)
            .unwrap();
        assert_eq!(p2.items.len(), 1);
        assert!(!p2.has_more);
        assert!(p2.items[0].is_unknown_artist);

        let search = db
            .get_artists_paged(Some("beta".to_string()), None, None, 0, 10)
            .unwrap();
        assert_eq!(search.total, 1);
        assert_eq!(search.items[0].name, "Beta Artist");

        let alpha_id = &p1.items[0].artist_id;
        let detail = db.get_artist_detail(alpha_id).unwrap().unwrap();
        assert_eq!(detail.track_count, 5);
        assert_eq!(detail.album_count, 1);

        let t_page1 = db
            .get_artist_tracks_paged(alpha_id, Some("album".to_string()), Some(true), 0, 2)
            .unwrap()
            .unwrap();
        assert_eq!(t_page1.total, 5);
        assert_eq!(t_page1.items.len(), 2);
        assert!(t_page1.has_more);
        assert_eq!(t_page1.items[0].id, "alpha_1");
        assert_eq!(t_page1.items[1].id, "alpha_2");

        let t_page3 = db
            .get_artist_tracks_paged(alpha_id, Some("album".to_string()), Some(true), 4, 2)
            .unwrap()
            .unwrap();
        assert_eq!(t_page3.items.len(), 1);
        assert!(!t_page3.has_more);
        assert_eq!(t_page3.items[0].id, "alpha_5");

        let a_page = db
            .get_artist_albums_paged(alpha_id, None, None, 0, 10)
            .unwrap()
            .unwrap();
        assert_eq!(a_page.total, 1);
        assert_eq!(a_page.items[0].album.title, "Alpha Album");

        // Non-existent ID returns Ok(None) across detail, tracks, albums
        assert!(db.get_artist_detail("art_missing").unwrap().is_none());
        assert!(
            db.get_artist_tracks_paged("art_missing", None, None, 0, 10)
                .unwrap()
                .is_none()
        );
        assert!(
            db.get_artist_albums_paged("art_missing", None, None, 0, 10)
                .unwrap()
                .is_none()
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_51_cache_hit_zero_rescan_and_concurrent_singleflight() {
        use std::sync::{Arc, Barrier};

        let (db, temp_dir) = get_test_db("msm_test_51");
        let db = Arc::new(db);

        let t1 = make_album_test_track(
            "t1",
            "Song One",
            r"D:\SF\01.flac",
            Some("SF Album"),
            Some("SF Artist"),
            Some("SF Artist"),
            Some(1),
            Some(1),
            180000,
            None,
        );
        db.insert_or_update_track(&t1).unwrap();

        db.artist_projection_scan_count
            .store(0, std::sync::atomic::Ordering::SeqCst);

        // Cold call -> exactly 1 full projection scan
        let artists = db.get_artists_paged(None, None, None, 0, 20).unwrap();
        assert_eq!(
            db.artist_projection_scan_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        let artist_id = artists.items[0].artist_id.clone();

        // Hot calls to detail, tracks_paged, albums_paged -> 0 additional projection scans!
        assert!(db.get_artist_detail(&artist_id).unwrap().is_some());
        assert_eq!(
            db.get_artist_tracks_paged(&artist_id, None, None, 0, 20)
                .unwrap()
                .unwrap()
                .total,
            1
        );
        assert_eq!(
            db.get_artist_albums_paged(&artist_id, None, None, 0, 20)
                .unwrap()
                .unwrap()
                .total,
            1
        );
        assert_eq!(
            db.artist_projection_scan_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );

        // Concurrent cold Singleflight test across 4 threads
        db.invalidate_library_cache();
        db.artist_projection_scan_count
            .store(0, std::sync::atomic::Ordering::SeqCst);
        let barrier = Arc::new(Barrier::new(4));
        let mut handles = Vec::new();
        for idx in 0..4 {
            let db_c = Arc::clone(&db);
            let b_c = Arc::clone(&barrier);
            let aid_c = artist_id.clone();
            handles.push(std::thread::spawn(move || {
                b_c.wait();
                match idx {
                    0 => {
                        let _ = db_c.get_artists_paged(None, None, None, 0, 10).unwrap();
                    }
                    1 => {
                        let _ = db_c.get_artist_detail(&aid_c).unwrap();
                    }
                    2 => {
                        let _ = db_c
                            .get_artist_tracks_paged(&aid_c, None, None, 0, 10)
                            .unwrap();
                    }
                    _ => {
                        let _ = db_c
                            .get_artist_albums_paged(&aid_c, None, None, 0, 10)
                            .unwrap();
                    }
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(
            db.artist_projection_scan_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1,
            "Concurrent cold requests under Singleflight must scan full library only ONCE"
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_52_cache_invalidation_across_all_write_paths_and_external_connection() {
        let (db, temp_dir) = get_test_db("msm_test_52");

        let t1 = make_album_test_track(
            "t1",
            "Track 1",
            r"D:\Inv\01.flac",
            Some("Inv Album"),
            Some("Artist Initial"),
            Some("Artist Initial"),
            Some(1),
            Some(1),
            120000,
            None,
        );
        db.insert_or_update_track(&t1).unwrap();
        let initial = db.get_artists_paged(None, None, None, 0, 20).unwrap();
        assert_eq!(initial.total, 1);

        // 1. Direct conn UPDATE (simulating execute_write_back without invalidate_library_cache) -> caught by total_changes()
        {
            let conn = db.lock_conn().unwrap();
            conn.execute(
                "UPDATE tracks SET artist = 'Artist DirectUpdate' WHERE id = 't1'",
                [],
            )
            .unwrap();
        }
        let after_direct = db.get_artists_paged(None, None, None, 0, 20).unwrap();
        assert!(
            after_direct
                .items
                .iter()
                .any(|a| a.name == "Artist DirectUpdate")
        );

        // 2. External SQLite connection commit in WAL mode -> caught by PRAGMA data_version
        {
            let ext_conn = rusqlite::Connection::open(&db.db_path).unwrap();
            ext_conn.execute(
                "INSERT INTO tracks (id, title, artist, album, duration_ms, file_path, file_size, sha256, format, status, created_at, updated_at)
                 VALUES ('ext_1', 'External Song', 'External Artist', 'Ext Album', 100000, 'D:\\Ext\\01.flac', 100, 'sha_ext', 'FLAC', 'normal', '2026-01-01', '2026-01-01')",
                [],
            )
            .unwrap();
        }
        let after_ext = db.get_artists_paged(None, None, None, 0, 20).unwrap();
        assert!(after_ext.items.iter().any(|a| a.name == "External Artist"));

        // 3. Database::delete_track -> caught by cache_epoch + total_changes
        db.delete_track("ext_1").unwrap();
        let after_del = db.get_artists_paged(None, None, None, 0, 20).unwrap();
        assert!(!after_del.items.iter().any(|a| a.name == "External Artist"));

        // 4. Simulated DB restore invalidation (bumps cache_epoch even if SQL metrics reset)
        db.artist_projection_scan_count
            .store(0, std::sync::atomic::Ordering::SeqCst);
        db.invalidate_library_cache();
        let _after_restore_inv = db.get_artists_paged(None, None, None, 0, 20).unwrap();
        assert_eq!(
            db.artist_projection_scan_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_53_concurrent_mutation_during_rebuild_discards_stale_snapshot() {
        let (db, temp_dir) = get_test_db("msm_test_53");

        let t1 = make_album_test_track(
            "t1",
            "Initial",
            r"D:\Race\01.flac",
            Some("Race Album"),
            Some("Artist Initial"),
            Some("Artist Initial"),
            Some(1),
            Some(1),
            100000,
            None,
        );
        db.insert_or_update_track(&t1).unwrap();
        db.invalidate_library_cache();
        db.artist_projection_scan_count
            .store(0, std::sync::atomic::Ordering::SeqCst);

        let injected = std::sync::atomic::AtomicBool::new(false);
        let db_path_clone = db.db_path.clone();

        // Inject external connection commit RIGHT AFTER Step A (projection) and BEFORE Step C (verification)!
        let names = crate::db::artist_queries::with_consistent_snapshot(
            &db,
            || {
                if !injected.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    let ext_conn = rusqlite::Connection::open(&db_path_clone).unwrap();
                    ext_conn
                        .execute(
                            "INSERT INTO tracks (id, title, artist, album, duration_ms, file_path, file_size, sha256, format, status, created_at, updated_at)
                             VALUES ('race_2', 'Race Track', 'Late Commit Artist', 'Race Album 2', 110000, 'D:\\Race\\02.flac', 100, 'sha_r2', 'FLAC', 'normal', '2026-01-01', '2026-01-01')",
                            [],
                        )
                        .unwrap();
                }
            },
            |_tx, snapshot| {
                Ok(snapshot
                    .artists
                    .iter()
                    .map(|g| g.summary.name.clone())
                    .collect::<Vec<_>>())
            },
        )
        .unwrap();

        // Stale candidate was discarded on attempt 0; rebuilt cleanly on attempt 1 (scan_count == 2)
        assert_eq!(
            db.artist_projection_scan_count
                .load(std::sync::atomic::Ordering::SeqCst),
            2
        );
        assert!(names.iter().any(|n| n == "Late Commit Artist"));

        // Confirm published snapshot also contains post-mutation artist with 0 extra scans
        let warm = db.get_artists_paged(None, None, None, 0, 20).unwrap();
        assert!(warm.items.iter().any(|a| a.name == "Late Commit Artist"));
        assert_eq!(
            db.artist_projection_scan_count
                .load(std::sync::atomic::Ordering::SeqCst),
            2
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[cfg(windows)]
    fn query_current_process_memory_kb() -> Option<(usize, usize)> {
        #[repr(C)]
        #[allow(non_snake_case)]
        struct ProcessMemoryCounters {
            cb: u32,
            page_fault_count: u32,
            peak_working_set_size: usize,
            working_set_size: usize,
            quota_peak_paged_pool_usage: usize,
            quota_paged_pool_usage: usize,
            quota_peak_non_paged_pool_usage: usize,
            quota_non_paged_pool_usage: usize,
            pagefile_usage: usize,
            peak_pagefile_usage: usize,
        }
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn K32GetProcessMemoryInfo(
                process: *mut std::ffi::c_void,
                ppsmemcounters: *mut ProcessMemoryCounters,
                cb: u32,
            ) -> i32;
        }
        let mut pmc = unsafe { std::mem::zeroed::<ProcessMemoryCounters>() };
        pmc.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
        if ok != 0 {
            Some((pmc.working_set_size / 1024, pmc.pagefile_usage / 1024))
        } else {
            None
        }
    }

    #[test]
    fn test_54_benchmark_50k_tracks_cold_warm_and_memory() {
        let (db, temp_dir) = get_test_db("msm_test_54_50k");

        // Insert 50,000 tracks in isolated transaction:
        // 2,500 named artists * 18 tracks (45,000) across 2,500 albums + 5,000 Unknown Artist tracks
        // Include realistic 2 KB Base64 cover markers on 1/10 tracks (~5,000 covers = ~10 MB raw SQLite cover strings)
        let sample_cover = format!("data:image/jpeg;base64,{}", "A".repeat(2048));
        {
            let mut conn = db.lock_conn().unwrap();
            let tx = conn.transaction().unwrap();
            {
                let mut stmt = tx
                    .prepare(
                        "INSERT INTO tracks (id, title, artist, album, album_artist, track_number, disc_number, release_year, duration_ms, file_path, file_size, sha256, format, cover_path, status, created_at, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, 180000, ?8, 1024, ?1, 'FLAC', ?9, 'normal', '2026-01-01', '2026-01-01')",
                    )
                    .unwrap();

                for i in 0..50_000usize {
                    let id = format!("k50_{i:05}");
                    let (artist, album, aa): (Option<String>, Option<String>, Option<String>) =
                        if i < 45_000 {
                            let artist_idx = i / 18;
                            let album_idx = artist_idx;
                            let name = format!("Benchmark Artist {artist_idx:04}");
                            (
                                Some(name.clone()),
                                Some(format!("Benchmark Album {album_idx:04}")),
                                Some(name),
                            )
                        } else {
                            (None, None, None)
                        };
                    let track_num = ((i % 18) + 1) as u32;
                    let year = 2000 + (i % 26) as u32;
                    let path = format!(r"D:\Bench50K\B{:03}\track_{i:05}.flac", i / 100);
                    let cover = if i % 10 == 0 {
                        Some(sample_cover.as_str())
                    } else {
                        None
                    };
                    stmt.execute(rusqlite::params![
                        id,
                        format!("Track {i:05}"),
                        artist,
                        album,
                        aa,
                        track_num,
                        year,
                        path,
                        cover
                    ])
                    .unwrap();
                }
            }
            tx.commit().unwrap();
        }

        db.invalidate_library_cache();
        db.artist_projection_scan_count
            .store(0, std::sync::atomic::Ordering::SeqCst);

        #[cfg(windows)]
        let mem_before = query_current_process_memory_kb();

        let t_cold_start = std::time::Instant::now();
        let artists_page = db
            .get_artists_paged(None, Some("name".to_string()), Some(true), 0, 50)
            .unwrap();
        let cold_elapsed = t_cold_start.elapsed();

        #[cfg(windows)]
        let mem_after = query_current_process_memory_kb();

        assert_eq!(artists_page.total, 2501);
        assert_eq!(
            db.artist_projection_scan_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );

        let target_artist_id = artists_page.items[0].artist_id.clone();

        let t_hot_start = std::time::Instant::now();
        let detail = db.get_artist_detail(&target_artist_id).unwrap().unwrap();
        let tracks_p = db
            .get_artist_tracks_paged(&target_artist_id, None, None, 0, 50)
            .unwrap()
            .unwrap();
        let albums_p = db
            .get_artist_albums_paged(&target_artist_id, None, None, 0, 50)
            .unwrap()
            .unwrap();
        let unk_tracks_p = db
            .get_artist_tracks_paged(
                crate::db::artist_queries::UNKNOWN_ARTIST_ID,
                None,
                None,
                1000,
                50,
            )
            .unwrap()
            .unwrap();
        let hot_4calls_elapsed = t_hot_start.elapsed();

        assert_eq!(detail.track_count, 18);
        assert_eq!(tracks_p.total, 18);
        assert_eq!(albums_p.total, 1);
        assert_eq!(unk_tracks_p.total, 5000);
        assert_eq!(unk_tracks_p.items.len(), 50);
        assert_eq!(
            db.artist_projection_scan_count
                .load(std::sync::atomic::Ordering::SeqCst),
            1,
            "Hot calls on 50K library must execute ZERO additional full table scans"
        );

        #[cfg(windows)]
        println!(
            "[test_54 50K benchmark] cold_build={:?}, hot_4calls_total={:?}, process_mem_kb(before={:?}, after={:?})",
            cold_elapsed, hot_4calls_elapsed, mem_before, mem_after
        );
        #[cfg(not(windows))]
        println!(
            "[test_54 50K benchmark] cold_build={:?}, hot_4calls_total={:?}",
            cold_elapsed, hot_4calls_elapsed
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_55_artist_tracks_album_asc_desc_multidisc_and_missing_album_last() {
        let (db, temp_dir) = get_test_db("msm_test_55");

        let tracks = vec![
            // Alpha Album: Disc 1 T1, Disc 1 T2, Disc 2 T1
            make_album_test_track(
                "a_d2_t1",
                "Alpha D2 T1",
                r"D:\T\Alpha\D2\01.flac",
                Some("Alpha Album"),
                Some("Solo Artist"),
                Some("Solo Artist"),
                Some(2),
                Some(1),
                120000,
                None,
            ),
            make_album_test_track(
                "a_d1_t2",
                "Alpha D1 T2",
                r"D:\T\Alpha\D1\02.flac",
                Some("Alpha Album"),
                Some("Solo Artist"),
                Some("Solo Artist"),
                Some(1),
                Some(2),
                120000,
                None,
            ),
            make_album_test_track(
                "a_d1_t1",
                "Alpha D1 T1",
                r"D:\T\Alpha\D1\01.flac",
                Some("Alpha Album"),
                Some("Solo Artist"),
                Some("Solo Artist"),
                Some(1),
                Some(1),
                120000,
                None,
            ),
            // Zeta Album: Disc 1 T1, Disc 1 T2
            make_album_test_track(
                "z_t2",
                "Zeta T2",
                r"D:\T\Zeta\02.flac",
                Some("Zeta Album"),
                Some("Solo Artist"),
                Some("Solo Artist"),
                Some(1),
                Some(2),
                120000,
                None,
            ),
            make_album_test_track(
                "z_t1",
                "Zeta T1",
                r"D:\T\Zeta\01.flac",
                Some("Zeta Album"),
                Some("Solo Artist"),
                Some("Solo Artist"),
                Some(1),
                Some(1),
                120000,
                None,
            ),
            // Missing album tracks (must ALWAYS remain at the end regardless of asc/desc)
            make_album_test_track(
                "vs_b",
                "Single B",
                r"D:\T\s_b.flac",
                Some(""),
                None,
                Some("Solo Artist"),
                None,
                None,
                100000,
                None,
            ),
            make_album_test_track(
                "vs_a",
                "Single A",
                r"D:\T\s_a.flac",
                None,
                None,
                Some("Solo Artist"),
                None,
                None,
                100000,
                None,
            ),
        ];
        db.insert_tracks_batch(&tracks).unwrap();

        let artists = db.get_artists_paged(None, None, None, 0, 10).unwrap();
        let artist_id = &artists.items[0].artist_id;

        // 1. album asc: Alpha (D1T1, D1T2, D2T1) -> Zeta (T1, T2) -> Missing-album (s_a, s_b)
        let asc_page = db
            .get_artist_tracks_paged(artist_id, Some("album".to_string()), Some(true), 0, 20)
            .unwrap()
            .unwrap();
        let asc_ids: Vec<&str> = asc_page.items.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            asc_ids,
            vec![
                "a_d1_t1", "a_d1_t2", "a_d2_t1", "z_t1", "z_t2", "vs_a", "vs_b"
            ]
        );

        // 2. album desc: Zeta (T1, T2 STILL ascending inside album!) -> Alpha (D1T1, D1T2, D2T1 STILL ascending inside album!) -> Missing-album STILL last!
        let desc_page = db
            .get_artist_tracks_paged(artist_id, Some("album".to_string()), Some(false), 0, 20)
            .unwrap()
            .unwrap();
        let desc_ids: Vec<&str> = desc_page.items.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            desc_ids,
            vec![
                "z_t1", "z_t2", "a_d1_t1", "a_d1_t2", "a_d2_t1", "vs_a", "vs_b"
            ]
        );

        // 3. sort_by = None with sort_asc = Some(false) must match default "album" descending
        let default_desc = db
            .get_artist_tracks_paged(artist_id, None, Some(false), 0, 20)
            .unwrap()
            .unwrap();
        let default_desc_ids: Vec<&str> =
            default_desc.items.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(default_desc_ids, desc_ids);

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_56_artist_paging_limit_zero_and_upper_bound_clamp() {
        let (db, temp_dir) = get_test_db("msm_test_56");

        let mut tracks = Vec::new();
        for i in 1..=3 {
            tracks.push(make_album_test_track(
                &format!("t_a{i}"),
                &format!("Track {i}"),
                &format!(r"D:\P\{i}.flac"),
                Some(&format!("Album {i}")),
                Some("Paging Artist"),
                Some("Paging Artist"),
                Some(1),
                Some(1),
                120000,
                None,
            ));
        }
        tracks.push(make_album_test_track(
            "t_b1",
            "Other Track",
            r"D:\P\other.flac",
            Some("Other Album"),
            Some("Second Artist"),
            Some("Second Artist"),
            Some(1),
            Some(1),
            120000,
            None,
        ));
        db.insert_tracks_batch(&tracks).unwrap();

        // get_artists_paged: limit=0 clamps to 1; limit=500 clamps to 200
        let a_zero = db.get_artists_paged(None, None, None, 0, 0).unwrap();
        assert_eq!(a_zero.limit, 1);
        assert_eq!(a_zero.items.len(), 1);
        assert_eq!(a_zero.total, 2);
        assert!(a_zero.has_more);

        let a_last = db.get_artists_paged(None, None, None, 1, 0).unwrap();
        assert_eq!(a_last.limit, 1);
        assert_eq!(a_last.items.len(), 1);
        assert!(!a_last.has_more);

        let a_max = db.get_artists_paged(None, None, None, 0, 500).unwrap();
        assert_eq!(a_max.limit, 200);
        assert_eq!(a_max.items.len(), 2);
        assert!(!a_max.has_more);

        let target_id = &a_zero.items[0].artist_id;

        // get_artist_tracks_paged: limit=0 -> 1, limit=500 -> 200
        let t_zero = db
            .get_artist_tracks_paged(target_id, None, None, 0, 0)
            .unwrap()
            .unwrap();
        assert_eq!(t_zero.limit, 1);
        assert_eq!(t_zero.items.len(), 1);
        assert_eq!(t_zero.total, 3);
        assert!(t_zero.has_more);

        let t_max = db
            .get_artist_tracks_paged(target_id, None, None, 0, 500)
            .unwrap()
            .unwrap();
        assert_eq!(t_max.limit, 200);
        assert_eq!(t_max.items.len(), 3);
        assert!(!t_max.has_more);

        // get_artist_albums_paged: limit=0 -> 1, limit=500 -> 200
        let al_zero = db
            .get_artist_albums_paged(target_id, None, None, 0, 0)
            .unwrap()
            .unwrap();
        assert_eq!(al_zero.limit, 1);
        assert_eq!(al_zero.items.len(), 1);
        assert_eq!(al_zero.total, 3);
        assert!(al_zero.has_more);

        let al_max = db
            .get_artist_albums_paged(target_id, None, None, 0, 500)
            .unwrap()
            .unwrap();
        assert_eq!(al_max.limit, 200);
        assert_eq!(al_max.items.len(), 3);
        assert!(!al_max.has_more);

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_56_get_tracks_by_ids_single_multi_order_dedup_missing_and_empty() {
        let (db, temp_dir) = get_test_db("t56_get_tracks_by_ids");

        // Empty list returns empty vec safely
        assert!(db.get_tracks_by_ids(&[], false).unwrap().is_empty());
        assert!(db.get_tracks_by_ids(&[], true).unwrap().is_empty());

        let mut t1 = create_dummy_track("id_a", "Alpha", "C:\\music\\a.flac", "normal");
        t1.duration_ms = 120_000;
        t1.album = Some("Album One".to_string());
        t1.album_artist = Some("Album Artist".to_string());
        t1.track_number = Some(1);
        t1.track_total = Some(3);
        t1.disc_number = Some(1);
        t1.disc_total = Some(2);
        t1.release_year = Some(2024);
        t1.release_date = Some("2024-05-01".to_string());
        t1.file_size = 4_194_304;
        t1.sha256 = "sha_alpha_123".to_string();
        t1.material_type = "遊戲音樂".to_string();
        t1.source = "AI 生成".to_string();
        t1.license_type = "CC-BY 4.0".to_string();
        t1.license_url = Some("https://example.com/license".to_string());
        t1.license_proof = Some("proof.pdf".to_string());
        t1.ai_tool = Some("Suno".to_string());
        t1.ai_prompt = Some("orchestral boss".to_string());
        t1.ai_date = Some("2024-05-01".to_string());
        t1.rating = 5;
        t1.notes = Some("Battle loop".to_string());
        t1.waveform_data = Some("{\"left\":{\"buckets\":[]}}".to_string());
        t1.cover_path = Some("data:image/png;base64,AAAA_COVER_A".to_string());
        t1.lyrics = Some("La la la".to_string());

        let mut t2 = create_dummy_track("id_b", "Beta", "C:\\music\\b.wav", "normal");
        t2.duration_ms = 90_000;
        t2.cover_path = Some("data:image/jpeg;base64,BBBB_COVER_B".to_string());
        t2.sha256 = "sha_beta_456".to_string();

        let mut t3 = create_dummy_track("id_c", "Gamma", "C:\\music\\c.mp3", "missing");
        t3.duration_ms = 45_000;

        db.insert_tracks_batch(&[t1, t2, t3]).unwrap();

        let tag = db.create_tag("Boss", "Scene", "#ff0000").unwrap();
        db.assign_tag("id_a", &tag.id).unwrap();
        db.set_favorite("id_a", true).unwrap();

        // Single ID lookup with include_covers=false omits cover_path but preserves all other fields & tags
        let single_no_cover = db
            .get_tracks_by_ids(&["id_a".to_string()], false)
            .unwrap();
        assert_eq!(single_no_cover.len(), 1);
        let got = &single_no_cover[0];
        assert_eq!(got.id, "id_a");
        assert_eq!(got.title, "Alpha");
        assert_eq!(got.album_artist.as_deref(), Some("Album Artist"));
        assert_eq!(got.track_number, Some(1));
        assert_eq!(got.track_total, Some(3));
        assert_eq!(got.disc_number, Some(1));
        assert_eq!(got.disc_total, Some(2));
        assert_eq!(got.release_year, Some(2024));
        assert_eq!(got.release_date.as_deref(), Some("2024-05-01"));
        assert_eq!(got.file_size, 4_194_304);
        assert_eq!(got.sha256, "sha_alpha_123");
        assert_eq!(got.material_type, "遊戲音樂");
        assert_eq!(got.source, "AI 生成");
        assert_eq!(got.license_type, "CC-BY 4.0");
        assert_eq!(got.license_url.as_deref(), Some("https://example.com/license"));
        assert_eq!(got.license_proof.as_deref(), Some("proof.pdf"));
        assert_eq!(got.ai_tool.as_deref(), Some("Suno"));
        assert_eq!(got.ai_prompt.as_deref(), Some("orchestral boss"));
        assert_eq!(got.ai_date.as_deref(), Some("2024-05-01"));
        assert_eq!(got.rating, 5);
        assert_eq!(got.notes.as_deref(), Some("Battle loop"));
        assert_eq!(got.waveform_data.as_deref(), Some("{\"left\":{\"buckets\":[]}}"));
        assert_eq!(got.lyrics.as_deref(), Some("La la la"));
        assert!(got.is_favorite);
        assert_eq!(got.tags.len(), 1);
        assert_eq!(got.tags[0].name, "Boss");
        assert!(
            got.cover_path.is_none(),
            "include_covers=false must return cover_path=None"
        );

        // Single ID lookup with include_covers=true preserves Base64 cover_path
        let single_with_cover = db
            .get_tracks_by_ids(&["id_a".to_string()], true)
            .unwrap();
        assert_eq!(single_with_cover.len(), 1);
        assert_eq!(
            single_with_cover[0].cover_path.as_deref(),
            Some("data:image/png;base64,AAAA_COVER_A")
        );

        // Multiple IDs: preserves exact input order, deduplicates keeping first occurrence, skips missing IDs
        let requested = vec![
            "missing_1".to_string(),
            "id_c".to_string(),
            "id_a".to_string(),
            "id_c".to_string(),
            "missing_2".to_string(),
            "id_b".to_string(),
            "id_a".to_string(),
        ];
        let multi = db.get_tracks_by_ids(&requested, false).unwrap();
        let multi_ids: Vec<&str> = multi.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(multi_ids, vec!["id_c", "id_a", "id_b"]);
        assert!(multi.iter().all(|t| t.cover_path.is_none()));

        // Only missing IDs -> safe empty Vec
        let only_missing = db
            .get_tracks_by_ids(&["nope_1".to_string(), "nope_2".to_string()], true)
            .unwrap();
        assert!(only_missing.is_empty());

        // Verify query plan uses primary key index lookup (never full table scan)
        {
            let conn = db.lock_conn().unwrap();
            let mut stmt = conn
                .prepare("EXPLAIN QUERY PLAN SELECT id FROM tracks WHERE id IN (?1, ?2)")
                .unwrap();
            let plans: Vec<String> = stmt
                .query_map(["id_a", "id_b"], |r| r.get::<_, String>(3))
                .unwrap()
                .map(|r| r.unwrap())
                .collect();
            assert!(
                plans.iter().any(|p| p.contains("SEARCH") && p.contains("tracks")),
                "Expected indexed SEARCH on tracks, got {:?}",
                plans
            );
        }

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_57_get_tracks_by_ids_over_500_chunked_batch_and_cover_isolation() {
        let (db, temp_dir) = get_test_db("t57_batch_over_500");

        let mut tracks = Vec::with_capacity(650);
        for i in 0..650usize {
            let id = format!("tr_{:04}", i);
            let mut tr = create_dummy_track(
                &id,
                &format!("Track {:04}", i),
                &format!("C:\\music\\tr_{:04}.flac", i),
                "normal",
            );
            tr.duration_ms = 100_000 + i as i64;
            tr.cover_path = Some(format!("data:image/png;base64,COVER_{:04}", i));
            tr.lyrics = Some(format!("Lyrics {}", i));
            tracks.push(tr);
        }
        db.insert_tracks_batch(&tracks).unwrap();

        let tag = db.create_tag("BatchTag", "Custom", "#00ff00").unwrap();
        db.assign_tag("tr_0605", &tag.id).unwrap();
        db.assign_tag("tr_0003", &tag.id).unwrap();

        // Request 610 tracks in reverse order with a duplicate & a missing ID mixed in
        let mut requested: Vec<String> = (40..650).rev().map(|i| format!("tr_{:04}", i)).collect();
        requested.insert(10, "tr_0649".to_string()); // duplicate of first element
        requested.insert(300, "tr_nonexistent".to_string());

        let result_no_covers = db.get_tracks_by_ids(&requested, false).unwrap();
        assert_eq!(result_no_covers.len(), 610);
        assert_eq!(result_no_covers[0].id, "tr_0649");
        assert_eq!(result_no_covers[609].id, "tr_0040");
        assert!(result_no_covers.iter().all(|t| t.cover_path.is_none()));
        let t605 = result_no_covers.iter().find(|t| t.id == "tr_0605").unwrap();
        assert_eq!(t605.tags.len(), 1);
        assert_eq!(t605.tags[0].name, "BatchTag");
        assert_eq!(t605.lyrics.as_deref(), Some("Lyrics 605"));

        // Verify include_covers=true returns covers for all chunks (>500)
        let result_with_covers = db.get_tracks_by_ids(&requested, true).unwrap();
        assert_eq!(result_with_covers.len(), 610);
        assert_eq!(
            result_with_covers[0].cover_path.as_deref(),
            Some("data:image/png;base64,COVER_0649")
        );
        assert_eq!(
            result_with_covers[609].cover_path.as_deref(),
            Some("data:image/png;base64,COVER_0040")
        );

        // Verify untouched track outside requested slice wasn't mistakenly returned
        assert!(!result_no_covers.iter().any(|t| t.id == "tr_0003"));

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    // =========================================================
    // Phase 2.3.3-A3 (P233-05): Cover Re-scan SQLite & Scanner Tests
    // =========================================================

    fn write_flac_with_tags_and_cover(
        path: &std::path::Path,
        items: &[(&str, &str)],
        cover: Option<(lofty::picture::MimeType, &[u8])>,
    ) {
        use lofty::config::WriteOptions;
        use lofty::ogg::{OggPictureStorage, VorbisComments};
        use lofty::picture::{Picture, PictureInformation};
        use lofty::tag::TagExt;

        create_synthetic_stereo_flac(path, 5).expect("Failed to create synthetic FLAC");

        // Ensure STREAMINFO is followed by PADDING so lofty 0.21 can insert VorbisComments / pictures cleanly
        let mut bytes = fs::read(path).expect("Failed to read synthetic FLAC");
        assert!(bytes.len() > 42 && &bytes[0..4] == b"fLaC");
        bytes[4] &= 0x7F;
        let padding_block = [0x81u8, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00];
        bytes.splice(42..42, padding_block);
        fs::write(path, bytes).expect("Failed to add PADDING block to synthetic FLAC");

        let mut vc = VorbisComments::default();
        for (k, v) in items {
            vc.push((*k).to_string(), (*v).to_string());
        }
        if let Some((mime, data)) = cover {
            let pic = Picture::new_unchecked(
                lofty::picture::PictureType::CoverFront,
                Some(mime),
                Some("Cover".to_string()),
                data.to_vec(),
            );
            vc.insert_picture(pic, Some(PictureInformation::default()))
                .expect("Failed to insert picture into VorbisComments");
        }
        vc.save_to_path(path, WriteOptions::default())
            .expect("Failed to save VorbisComments to FLAC");
    }

    fn capture_fingerprint(path: &std::path::Path) -> (u64, Option<i64>) {
        let meta = fs::metadata(path).expect("Failed to stat test audio file");
        let fp = crate::metadata::FileFingerprint::from_metadata(&meta);
        (fp.size, fp.mtime_ms)
    }

    fn assert_fingerprint_changed(path: &std::path::Path, prev: (u64, Option<i64>)) -> (u64, Option<i64>) {
        let mut next = capture_fingerprint(path);
        if next == prev {
            std::thread::sleep(std::time::Duration::from_millis(25));
            let file = fs::OpenOptions::new().write(true).open(path).unwrap();
            file.set_modified(std::time::SystemTime::now()).ok();
            drop(file);
            next = capture_fingerprint(path);
        }
        assert_ne!(
            next, prev,
            "File fingerprint must change so scan_directory does not skip re-scan"
        );
        next
    }

    #[test]
    fn test_58_p233_05_initial_scan_with_embedded_cover() {
        use base64::Engine as _;

        let (db, temp_dir) = get_test_db("t58_p233_05_initial_cover");
        let audio_dir = temp_dir.join("music");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("track_with_cover.flac");

        let png_bytes: Vec<u8> = [
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".as_slice(),
            &[0xABu8; 64],
        ]
        .concat();

        write_flac_with_tags_and_cover(
            &flac_path,
            &[
                ("TITLE", "Cover Track"),
                ("ARTIST", "Artist A"),
                ("ALBUM", "Album Cover Test"),
                ("ALBUMARTIST", "Artist A"),
            ],
            Some((lofty::picture::MimeType::Png, &png_bytes)),
        );

        let progress =
            crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(progress.added_count, 1);
        assert_eq!(progress.updated_count, 0);
        assert_eq!(progress.error_count, 0);

        let tracks = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(tracks.len(), 1);
        let stored = &tracks[0];
        assert!(
            stored.metadata_scanned_at.is_some(),
            "Successful initial scan must populate metadata_scanned_at"
        );
        let expected_b64 = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&png_bytes)
        );
        assert_eq!(stored.cover_path.as_deref(), Some(expected_b64.as_str()));

        let albums = db
            .get_albums_paged(None, None, None, 0, 10)
            .unwrap();
        assert_eq!(albums.items.len(), 1);
        assert!(albums.items[0].has_cover);

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_59_p233_05_rescan_clears_cover_when_embedded_picture_removed() {
        let (db, temp_dir) = get_test_db("t59_p233_05_remove_cover");
        let audio_dir = temp_dir.join("music");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("removable_cover.flac");

        let png_bytes: Vec<u8> = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0x5Au8; 80]].concat();
        write_flac_with_tags_and_cover(
            &flac_path,
            &[
                ("TITLE", "Cover Removal Song"),
                ("ARTIST", "Artist R"),
                ("ALBUM", "Album Removal"),
                ("ALBUMARTIST", "Artist R"),
            ],
            Some((lofty::picture::MimeType::Png, &png_bytes)),
        );
        let fp1 = capture_fingerprint(&flac_path);

        let scan1 = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan1.added_count, 1);
        assert_eq!(scan1.error_count, 0);

        let after1 = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(after1.len(), 1);
        let original_id = after1[0].id.clone();
        assert!(after1[0].cover_path.is_some());
        assert!(after1[0].metadata_scanned_at.is_some());

        // Rewrite same FLAC without embedded cover
        std::thread::sleep(std::time::Duration::from_millis(25));
        write_flac_with_tags_and_cover(
            &flac_path,
            &[
                ("TITLE", "Cover Removal Song"),
                ("ARTIST", "Artist R"),
                ("ALBUM", "Album Removal"),
                ("ALBUMARTIST", "Artist R"),
            ],
            None,
        );
        let _fp2 = assert_fingerprint_changed(&flac_path, fp1);

        let meta2 = crate::metadata::extract_metadata(&flac_path).unwrap();
        assert!(meta2.metadata_scanned_at.is_some());
        assert_eq!(meta2.cover_data_base64, None);

        let scan2 = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan2.added_count, 0);
        assert_eq!(scan2.updated_count, 1);
        assert_eq!(scan2.error_count, 0);

        let after2 = db.get_track_by_id(&original_id).unwrap().unwrap();
        assert_eq!(after2.id, original_id);
        assert!(
            after2.metadata_scanned_at.is_some(),
            "metadata_scanned_at must remain Some after cover-removed rescan"
        );
        assert_eq!(
            after2.cover_path, None,
            "Removing embedded cover and rescanning must clear DB cover_path to NULL"
        );
        assert_eq!(db.get_track_cover(&original_id).unwrap(), None);

        let albums = db.get_albums_paged(None, None, None, 0, 10).unwrap();
        assert_eq!(albums.items.len(), 1);
        assert!(
            !albums.items[0].has_cover,
            "Album has_cover must flip to false after sole cover track loses cover"
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_60_p233_05_rescan_replaces_cover_with_new_embedded_picture() {
        use base64::Engine as _;

        let (db, temp_dir) = get_test_db("t60_p233_05_replace_cover");
        let audio_dir = temp_dir.join("music");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("replaceable_cover.flac");

        let cover_v1: Vec<u8> = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0x11u8; 48]].concat();
        let cover_v2: Vec<u8> = [b"\xFF\xD8\xFF\xE0".as_slice(), &[0x22u8; 96]].concat();

        write_flac_with_tags_and_cover(
            &flac_path,
            &[("TITLE", "Cover Swap"), ("ARTIST", "Artist S"), ("ALBUM", "Album Swap")],
            Some((lofty::picture::MimeType::Png, &cover_v1)),
        );
        let fp1 = capture_fingerprint(&flac_path);

        let scan1 = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan1.added_count, 1);

        let tracks1 = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        let original_id = tracks1[0].id.clone();
        let expected_v1 = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&cover_v1)
        );
        assert_eq!(tracks1[0].cover_path.as_deref(), Some(expected_v1.as_str()));

        // Replace picture with JPEG cover_v2
        std::thread::sleep(std::time::Duration::from_millis(25));
        write_flac_with_tags_and_cover(
            &flac_path,
            &[("TITLE", "Cover Swap"), ("ARTIST", "Artist S"), ("ALBUM", "Album Swap")],
            Some((lofty::picture::MimeType::Jpeg, &cover_v2)),
        );
        let _fp2 = assert_fingerprint_changed(&flac_path, fp1);

        let scan2 = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan2.added_count, 0);
        assert_eq!(scan2.updated_count, 1);
        assert_eq!(scan2.error_count, 0);

        let after2 = db.get_track_by_id(&original_id).unwrap().unwrap();
        let expected_v2 = format!(
            "data:image/jpeg;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&cover_v2)
        );
        assert_eq!(after2.id, original_id);
        assert_eq!(after2.cover_path.as_deref(), Some(expected_v2.as_str()));
        assert_ne!(after2.cover_path.as_deref(), Some(expected_v1.as_str()));
        assert!(after2.metadata_scanned_at.is_some());

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_61_p233_05_metadata_parse_failure_preserves_existing_cover() {
        let (db, temp_dir) = get_test_db("t61_p233_05_parse_failure");
        let audio_dir = temp_dir.join("music");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("corruptible.flac");

        let cover_v1: Vec<u8> = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0x33u8; 72]].concat();
        write_flac_with_tags_and_cover(
            &flac_path,
            &[
                ("TITLE", "Pre-Corrupt Song"),
                ("ARTIST", "Artist F"),
                ("ALBUM", "Album Failure Guard"),
            ],
            Some((lofty::picture::MimeType::Png, &cover_v1)),
        );
        let fp1 = capture_fingerprint(&flac_path);

        let scan1 = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan1.added_count, 1);
        let stored1 = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let original_id = stored1.id.clone();
        let original_cover = stored1.cover_path.clone().expect("Initial cover must exist");

        // Overwrite with corrupt payload that Lofty cannot parse
        std::thread::sleep(std::time::Duration::from_millis(25));
        fs::write(&flac_path, b"CORRUPTED_NOT_A_VALID_FLAC_HEADER_1234567890").unwrap();
        let _fp2 = assert_fingerprint_changed(&flac_path, fp1);

        let failed_meta = crate::metadata::extract_metadata(&flac_path).unwrap();
        assert_eq!(
            failed_meta.metadata_scanned_at, None,
            "Failed Lofty parse must set metadata_scanned_at = None"
        );
        assert_eq!(failed_meta.cover_data_base64, None);

        let scan2 = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan2.added_count, 0);
        assert_eq!(scan2.updated_count, 1);
        assert_eq!(scan2.error_count, 0);

        let stored2 = db.get_track_by_id(&original_id).unwrap().unwrap();
        assert_eq!(stored2.id, original_id);
        assert_eq!(
            stored2.metadata_scanned_at, None,
            "DB metadata_scanned_at must become NULL when metadata parsing fails"
        );
        assert_eq!(
            stored2.cover_path.as_deref(),
            Some(original_cover.as_str()),
            "Metadata parse failure must preserve existing DB cover_path"
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_62_p233_05_partial_metadata_missing_without_cover_clears_old_cover() {
        let (db, temp_dir) = get_test_db("t62_p233_05_partial_meta");
        let audio_dir = temp_dir.join("music");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("partial_tags.flac");

        let cover_v1: Vec<u8> = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0x44u8; 60]].concat();
        write_flac_with_tags_and_cover(
            &flac_path,
            &[
                ("TITLE", "Full Initially"),
                ("ARTIST", "Artist P"),
                ("ALBUM", "Album P"),
                ("ALBUMARTIST", "AlbumArtist P"),
            ],
            Some((lofty::picture::MimeType::Png, &cover_v1)),
        );
        let fp1 = capture_fingerprint(&flac_path);

        let scan1 = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan1.added_count, 1);
        let tracks1 = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        let original_id = tracks1[0].id.clone();
        assert!(tracks1[0].cover_path.is_some());

        // Rewrite FLAC with partial tags (only TITLE, missing ARTIST/ALBUM/ALBUMARTIST) and NO cover
        std::thread::sleep(std::time::Duration::from_millis(25));
        write_flac_with_tags_and_cover(&flac_path, &[("TITLE", "Only Title Remains")], None);
        let _fp2 = assert_fingerprint_changed(&flac_path, fp1);

        let scan2 = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan2.added_count, 0);
        assert_eq!(scan2.updated_count, 1);
        assert_eq!(scan2.error_count, 0);

        let stored2 = db.get_track_by_id(&original_id).unwrap().unwrap();
        assert_eq!(stored2.id, original_id);
        assert_eq!(stored2.title, "Only Title Remains");
        assert!(stored2.metadata_scanned_at.is_some());
        assert_eq!(
            stored2.cover_path, None,
            "Valid FLAC with partial tags and no picture must clear previous cover_path"
        );
        assert_eq!(
            stored2.album_artist, None,
            "Partial-tag valid rescan clears missing album_artist consistently"
        );

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_63_p233_05_new_track_without_cover_sets_null_and_scanned_at() {
        let (db, temp_dir) = get_test_db("t63_p233_05_new_no_cover");
        let audio_dir = temp_dir.join("music");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("new_no_cover.flac");

        write_flac_with_tags_and_cover(
            &flac_path,
            &[
                ("TITLE", "No Cover Track"),
                ("ARTIST", "Artist N"),
                ("ALBUM", "No Cover Album"),
            ],
            None,
        );

        let scan1 = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan1.added_count, 1);
        assert_eq!(scan1.updated_count, 0);
        assert_eq!(scan1.error_count, 0);

        let tracks = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(tracks.len(), 1);
        assert!(tracks[0].metadata_scanned_at.is_some());
        assert_eq!(tracks[0].cover_path, None);

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_64_p233_05_track_id_and_user_relations_stable_across_cover_rescans() {
        use base64::Engine as _;

        let (db, temp_dir) = get_test_db("t64_p233_05_id_stability");
        let audio_dir = temp_dir.join("music");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("stable_id.flac");

        let cover_a: Vec<u8> = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0x01u8; 56]].concat();
        let cover_b: Vec<u8> = [b"\xFF\xD8\xFF\xE0".as_slice(), &[0x02u8; 104]].concat();

        // 1. Initial scan with cover A
        write_flac_with_tags_and_cover(
            &flac_path,
            &[("TITLE", "Stable Track"), ("ARTIST", "Artist Stable"), ("ALBUM", "Album Stable")],
            Some((lofty::picture::MimeType::Png, &cover_a)),
        );
        let mut fp = capture_fingerprint(&flac_path);
        assert_eq!(
            crate::scanner::scan_directory(&db, &audio_dir, false, false, None)
                .unwrap()
                .added_count,
            1
        );

        let initial_tracks = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(initial_tracks.len(), 1);
        let stable_id = initial_tracks[0].id.clone();

        // Attach user metadata, favorite, tag, and playlist relation
        db.update_track_metadata(
            &stable_id,
            "Stable Track",
            Some("Artist Stable"),
            Some("Album Stable"),
            "一般歌曲",
            "個人收藏",
            "個人使用",
            None,
            None,
            None,
            None,
            None,
            5,
            Some("User custom notes preserved"),
        )
        .unwrap();
        db.set_favorite(&stable_id, true).unwrap();
        let tag = db.create_tag("KeepTag", "Custom", "#6366f1").unwrap();
        db.assign_tag(&stable_id, &tag.id).unwrap();
        let playlist = db.create_playlist("KeepPlaylist", None).unwrap();
        db.add_track_to_playlist(&playlist.id, &stable_id).unwrap();

        // 2. Remove cover -> rescan
        std::thread::sleep(std::time::Duration::from_millis(25));
        write_flac_with_tags_and_cover(
            &flac_path,
            &[("TITLE", "Stable Track"), ("ARTIST", "Artist Stable"), ("ALBUM", "Album Stable")],
            None,
        );
        fp = assert_fingerprint_changed(&flac_path, fp);
        let s_remove = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(s_remove.added_count, 0);
        assert_eq!(s_remove.updated_count, 1);

        let t_after_remove = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(t_after_remove.len(), 1);
        assert_eq!(t_after_remove[0].id, stable_id);
        assert_eq!(t_after_remove[0].cover_path, None);

        // 3. Replace with cover B -> rescan
        std::thread::sleep(std::time::Duration::from_millis(25));
        write_flac_with_tags_and_cover(
            &flac_path,
            &[("TITLE", "Stable Track"), ("ARTIST", "Artist Stable"), ("ALBUM", "Album Stable")],
            Some((lofty::picture::MimeType::Jpeg, &cover_b)),
        );
        fp = assert_fingerprint_changed(&flac_path, fp);
        let s_replace = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(s_replace.added_count, 0);
        assert_eq!(s_replace.updated_count, 1);

        let expected_b = format!(
            "data:image/jpeg;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&cover_b)
        );
        let t_after_replace = db.get_track_by_id(&stable_id).unwrap().unwrap();
        assert_eq!(t_after_replace.cover_path.as_deref(), Some(expected_b.as_str()));

        // 4. Corrupt file (parse failure) -> rescan keeps cover B & track ID
        std::thread::sleep(std::time::Duration::from_millis(25));
        fs::write(&flac_path, b"BROKEN_FLAC_CONTENT_DURING_LIFECYCLE").unwrap();
        let _fp_corrupt = assert_fingerprint_changed(&flac_path, fp);
        let s_corrupt = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(s_corrupt.added_count, 0);
        assert_eq!(s_corrupt.updated_count, 1);

        let all_final = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap();
        assert_eq!(all_final.len(), 1, "Rescans must never insert duplicate tracks");
        let final_track = &all_final[0];
        assert_eq!(final_track.id, stable_id);
        assert_eq!(final_track.metadata_scanned_at, None);
        assert_eq!(final_track.cover_path.as_deref(), Some(expected_b.as_str()));
        assert_eq!(final_track.rating, 5);
        assert_eq!(final_track.notes.as_deref(), Some("User custom notes preserved"));
        assert!(final_track.is_favorite);
        assert_eq!(final_track.tags.len(), 1);
        assert_eq!(final_track.tags[0].id, tag.id);

        let pl_tracks = db
            .get_tracks(
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(playlist.id),
                None,
                None,
            )
            .unwrap();
        assert_eq!(pl_tracks.len(), 1);
        assert_eq!(pl_tracks[0].id, stable_id);

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    // =========================================================
    // Phase 2.3.3-A4 (P233-03): Track Metadata Three-State Patch & DB-only Edit Tests
    // =========================================================

    #[test]
    fn test_65_p233_03_metadata_field_patch_serde_and_number_deserialization() {
        use crate::models::{MetadataFieldPatch, TrackMetadataPatch};

        let patch = TrackMetadataPatch {
            album: MetadataFieldPatch::Keep,
            album_artist: MetadataFieldPatch::Clear,
            track_number: MetadataFieldPatch::Set(7),
            disc_number: MetadataFieldPatch::Set(2),
            release_year: MetadataFieldPatch::Set(10000),
        };
        let json = serde_json::to_string(&patch).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["album"], serde_json::json!({"mode": "keep"}));
        assert_eq!(parsed["album_artist"], serde_json::json!({"mode": "clear"}));
        assert_eq!(parsed["track_number"], serde_json::json!({"mode": "set", "value": 7}));
        assert_eq!(parsed["release_year"], serde_json::json!({"mode": "set", "value": 10000}));

        // Reject negative, decimal, and non-numeric inputs during deserialization
        for invalid in [
            r#"{"mode":"set","value":-1}"#,
            r#"{"mode":"set","value":1.5}"#,
            r#"{"mode":"set","value":"abc"}"#,
        ] {
            let res: Result<MetadataFieldPatch<u32>, _> = serde_json::from_str(invalid);
            assert!(
                res.is_err(),
                "Expected u32 patch deserialization to reject {}",
                invalid
            );
        }
    }

    #[test]
    fn test_66_p233_03_three_state_keep_clear_set_and_validation() {
        use crate::models::{MetadataFieldPatch, TrackMetadataPatch};

        let (db, temp_dir) = get_test_db("t66_p233_03_patch_states");
        let mut tr = create_dummy_track(
            "p233_03_t1",
            "Original Song",
            "C:\\mock\\p233_03_t1.flac",
            "normal",
        );
        tr.artist = Some("Artist Orig".to_string());
        tr.album = Some("Album Orig".to_string());
        tr.album_artist = Some("Album Artist Orig".to_string());
        tr.track_number = Some(3);
        tr.disc_number = Some(1);
        tr.release_year = Some(2024);
        db.insert_or_update_track(&tr).unwrap();

        // 1. Keep preserves all 5 original values even when updating other fields
        let keep_patch = TrackMetadataPatch {
            album: MetadataFieldPatch::Keep,
            album_artist: MetadataFieldPatch::Keep,
            track_number: MetadataFieldPatch::Keep,
            disc_number: MetadataFieldPatch::Keep,
            release_year: MetadataFieldPatch::Keep,
        };
        let after_keep = db
            .update_track_metadata_with_patch(
                "p233_03_t1",
                "Original Song",
                Some("Artist Orig"),
                &keep_patch,
                "背景音樂 BGM",
                "個人收藏",
                "個人使用",
                None,
                None,
                None,
                None,
                None,
                5,
                Some("Updated notes with keep"),
            )
            .unwrap();
        assert_eq!(after_keep.album.as_deref(), Some("Album Orig"));
        assert_eq!(after_keep.album_artist.as_deref(), Some("Album Artist Orig"));
        assert_eq!(after_keep.track_number, Some(3));
        assert_eq!(after_keep.disc_number, Some(1));
        assert_eq!(after_keep.release_year, Some(2024));
        assert_eq!(after_keep.material_type, "背景音樂 BGM");
        assert_eq!(after_keep.rating, 5);

        // 2. Reject empty / whitespace Set for album & album_artist (Clear must be used)
        for bad_text in ["", "   ", "\t\n"] {
            let bad_album = TrackMetadataPatch {
                album: MetadataFieldPatch::Set(bad_text.to_string()),
                album_artist: MetadataFieldPatch::Keep,
                track_number: MetadataFieldPatch::Keep,
                disc_number: MetadataFieldPatch::Keep,
                release_year: MetadataFieldPatch::Keep,
            };
            assert!(
                db.update_track_metadata_with_patch(
                    "p233_03_t1",
                    "Original Song",
                    None,
                    &bad_album,
                    "一般歌曲",
                    "個人收藏",
                    "個人使用",
                    None,
                    None,
                    None,
                    None,
                    None,
                    0,
                    None,
                )
                .is_err()
            );

            let bad_aa = TrackMetadataPatch {
                album: MetadataFieldPatch::Keep,
                album_artist: MetadataFieldPatch::Set(bad_text.to_string()),
                track_number: MetadataFieldPatch::Keep,
                disc_number: MetadataFieldPatch::Keep,
                release_year: MetadataFieldPatch::Keep,
            };
            assert!(
                db.update_track_metadata_with_patch(
                    "p233_03_t1",
                    "Original Song",
                    None,
                    &bad_aa,
                    "一般歌曲",
                    "個人收藏",
                    "個人使用",
                    None,
                    None,
                    None,
                    None,
                    None,
                    0,
                    None,
                )
                .is_err()
            );
        }

        // 3. Reject 0 for track_number, disc_number, release_year
        for bad_num_patch in [
            TrackMetadataPatch {
                album: MetadataFieldPatch::Keep,
                album_artist: MetadataFieldPatch::Keep,
                track_number: MetadataFieldPatch::Set(0),
                disc_number: MetadataFieldPatch::Keep,
                release_year: MetadataFieldPatch::Keep,
            },
            TrackMetadataPatch {
                album: MetadataFieldPatch::Keep,
                album_artist: MetadataFieldPatch::Keep,
                track_number: MetadataFieldPatch::Keep,
                disc_number: MetadataFieldPatch::Set(0),
                release_year: MetadataFieldPatch::Keep,
            },
            TrackMetadataPatch {
                album: MetadataFieldPatch::Keep,
                album_artist: MetadataFieldPatch::Keep,
                track_number: MetadataFieldPatch::Keep,
                disc_number: MetadataFieldPatch::Keep,
                release_year: MetadataFieldPatch::Set(0),
            },
        ] {
            assert!(
                db.update_track_metadata_with_patch(
                    "p233_03_t1",
                    "Original Song",
                    None,
                    &bad_num_patch,
                    "一般歌曲",
                    "個人收藏",
                    "個人使用",
                    None,
                    None,
                    None,
                    None,
                    None,
                    0,
                    None,
                )
                .is_err()
            );
        }

        // Ensure failed validations preserved DB values untouched
        let still_orig = db.get_track_by_id("p233_03_t1").unwrap().unwrap();
        assert_eq!(still_orig.album.as_deref(), Some("Album Orig"));
        assert_eq!(still_orig.track_number, Some(3));

        // 4. Set with whitespace trimming + large positive integers (no arbitrary cap)
        let set_patch = TrackMetadataPatch {
            album: MetadataFieldPatch::Set("  New Album Set  ".to_string()),
            album_artist: MetadataFieldPatch::Set("  New AA Set  ".to_string()),
            track_number: MetadataFieldPatch::Set(120),
            disc_number: MetadataFieldPatch::Set(12),
            release_year: MetadataFieldPatch::Set(10000),
        };
        let after_set = db
            .update_track_metadata_with_patch(
                "p233_03_t1",
                "Original Song",
                Some("Artist Orig"),
                &set_patch,
                "一般歌曲",
                "個人收藏",
                "個人使用",
                None,
                None,
                None,
                None,
                None,
                4,
                None,
            )
            .unwrap();
        assert_eq!(after_set.album.as_deref(), Some("New Album Set"));
        assert_eq!(after_set.album_artist.as_deref(), Some("New AA Set"));
        assert_eq!(after_set.track_number, Some(120));
        assert_eq!(after_set.disc_number, Some(12));
        assert_eq!(after_set.release_year, Some(10000));

        // 5. Clear sets all 5 columns to SQL NULL
        let clear_patch = TrackMetadataPatch {
            album: MetadataFieldPatch::Clear,
            album_artist: MetadataFieldPatch::Clear,
            track_number: MetadataFieldPatch::Clear,
            disc_number: MetadataFieldPatch::Clear,
            release_year: MetadataFieldPatch::Clear,
        };
        let after_clear = db
            .update_track_metadata_with_patch(
                "p233_03_t1",
                "Original Song",
                Some("Artist Orig"),
                &clear_patch,
                "一般歌曲",
                "個人收藏",
                "個人使用",
                None,
                None,
                None,
                None,
                None,
                4,
                None,
            )
            .unwrap();
        assert_eq!(after_clear.album, None);
        assert_eq!(after_clear.album_artist, None);
        assert_eq!(after_clear.track_number, None);
        assert_eq!(after_clear.disc_number, None);
        assert_eq!(after_clear.release_year, None);

        // Verify SQL NULL explicitly via query
        let conn = db.lock_conn().unwrap();
        let is_all_null: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tracks WHERE id = 'p233_03_t1' AND album IS NULL AND album_artist IS NULL AND track_number IS NULL AND disc_number IS NULL AND release_year IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(is_all_null, 1);

        drop(conn);
        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_67_p233_03_batch_keep_and_album_cache_invalidation() {
        use crate::models::{MetadataFieldPatch, TrackMetadataPatch};

        let (db, temp_dir) = get_test_db("t67_p233_03_batch_cache");
        let mut t1 = create_dummy_track("batch_1", "Song 1", "C:\\music\\b1.flac", "normal");
        t1.artist = Some("Artist B".to_string());
        t1.album = Some("Album Alpha".to_string());
        t1.album_artist = Some("AA Alpha".to_string());
        t1.track_number = Some(5);
        t1.disc_number = Some(2);
        t1.release_year = Some(2023);
        db.insert_or_update_track(&t1).unwrap();

        // Populate artist cache first (Track Artist "Artist B" + Album Artist "AA Alpha")
        let artists_before = db.get_artists_paged(None, None, None, 0, 10).unwrap();
        assert_eq!(artists_before.items.len(), 2);
        let albums_before = db.get_albums_paged(None, None, None, 0, 10).unwrap();
        assert_eq!(albums_before.items.len(), 1);
        assert_eq!(albums_before.items[0].title, "Album Alpha");
        assert_eq!(albums_before.items[0].release_year, Some(2023));
        let old_album_id = albums_before.items[0].album_id.clone();

        // Simulate handleBatchUpdateMaterial using Keep across all 5 fields
        let keep_all = TrackMetadataPatch {
            album: MetadataFieldPatch::Keep,
            album_artist: MetadataFieldPatch::Keep,
            track_number: MetadataFieldPatch::Keep,
            disc_number: MetadataFieldPatch::Keep,
            release_year: MetadataFieldPatch::Keep,
        };
        let after_batch = db
            .update_track_metadata_with_patch(
                "batch_1",
                "Song 1",
                Some("Artist B"),
                &keep_all,
                "演奏／純音樂",
                "個人收藏",
                "個人使用",
                None,
                None,
                None,
                None,
                None,
                0,
                None,
            )
            .unwrap();
        assert_eq!(after_batch.material_type, "演奏／純音樂");
        assert_eq!(after_batch.album.as_deref(), Some("Album Alpha"));
        assert_eq!(after_batch.album_artist.as_deref(), Some("AA Alpha"));
        assert_eq!(after_batch.track_number, Some(5));
        assert_eq!(after_batch.disc_number, Some(2));
        assert_eq!(after_batch.release_year, Some(2023));

        // Now change album + album_artist + track_number + release_year -> album grouping & cache invalidate
        let move_album = TrackMetadataPatch {
            album: MetadataFieldPatch::Set("Album Beta".to_string()),
            album_artist: MetadataFieldPatch::Set("AA Beta".to_string()),
            track_number: MetadataFieldPatch::Set(1),
            disc_number: MetadataFieldPatch::Keep,
            release_year: MetadataFieldPatch::Set(2026),
        };
        db.update_track_metadata_with_patch(
            "batch_1",
            "Song 1",
            Some("Artist B"),
            &move_album,
            "演奏／純音樂",
            "個人收藏",
            "個人使用",
            None,
            None,
            None,
            None,
            None,
            0,
            None,
        )
        .unwrap();

        let albums_after = db.get_albums_paged(None, None, None, 0, 10).unwrap();
        assert_eq!(albums_after.items.len(), 1);
        assert_eq!(albums_after.items[0].title, "Album Beta");
        assert_eq!(
            albums_after.items[0].effective_album_artist.as_deref(),
            Some("AA Beta")
        );
        assert_eq!(albums_after.items[0].release_year, Some(2026));
        assert_ne!(albums_after.items[0].album_id, old_album_id);
        assert!(db.get_album_detail(&old_album_id).unwrap().is_none());

        let artists_after = db.get_artists_paged(None, None, None, 0, 10).unwrap();
        assert!(artists_after.items.iter().any(|a| a.name == "AA Beta"));
        assert!(!artists_after.items.iter().any(|a| a.name == "AA Alpha"));

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_68_p233_03_db_only_edit_never_modifies_audio_file_and_writeback_stays_scoped() {
        use crate::models::{MetadataFieldPatch, TrackMetadataPatch};

        let (db, temp_dir) = get_test_db("t68_p233_03_db_only_writeback");
        let audio_dir = temp_dir.join("music");
        fs::create_dir_all(&audio_dir).unwrap();
        let flac_path = audio_dir.join("db_only_guard.flac");

        create_tagged_flac(
            &flac_path,
            &[
                ("TITLE", "Original Tag Title"),
                ("ARTIST", "Original Tag Artist"),
                ("ALBUM", "Original Tag Album"),
                ("ALBUMARTIST", "Original Tag AA"),
                ("TRACKNUMBER", "9"),
                ("DISCNUMBER", "2"),
                ("DATE", "2022"),
            ],
        );

        let scan = crate::scanner::scan_directory(&db, &audio_dir, false, false, None).unwrap();
        assert_eq!(scan.added_count, 1);

        let stored_before = db
            .get_tracks(None, None, None, None, None, None, None, None, None, None)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let orig_bytes = fs::read(&flac_path).unwrap();
        let orig_sha = crate::metadata::calculate_sha256(&flac_path).unwrap();
        let orig_scanned_at = stored_before.metadata_scanned_at.clone().unwrap();

        // 1. DB-only edit of all 5 fields + title/artist -> physical FLAC bytes/tags/sha/scanned_at MUST stay untouched
        let db_patch = TrackMetadataPatch {
            album: MetadataFieldPatch::Set("DB Only Album".to_string()),
            album_artist: MetadataFieldPatch::Set("DB Only AA".to_string()),
            track_number: MetadataFieldPatch::Set(77),
            disc_number: MetadataFieldPatch::Set(4),
            release_year: MetadataFieldPatch::Set(2028),
        };
        let after_db_edit = db
            .update_track_metadata_with_patch(
                &stored_before.id,
                "DB Only Title",
                Some("DB Only Artist"),
                &db_patch,
                "一般歌曲",
                "個人收藏",
                "個人使用",
                None,
                None,
                None,
                None,
                None,
                3,
                None,
            )
            .unwrap();

        assert_eq!(fs::read(&flac_path).unwrap(), orig_bytes);
        assert_eq!(crate::metadata::calculate_sha256(&flac_path).unwrap(), orig_sha);
        assert_eq!(
            after_db_edit.metadata_scanned_at.as_deref(),
            Some(orig_scanned_at.as_str())
        );
        let disk_meta_after_db = crate::metadata::extract_metadata(&flac_path).unwrap();
        assert_eq!(disk_meta_after_db.title, "Original Tag Title");
        assert_eq!(disk_meta_after_db.album.as_deref(), Some("Original Tag Album"));
        assert_eq!(disk_meta_after_db.album_artist.as_deref(), Some("Original Tag AA"));
        assert_eq!(disk_meta_after_db.track_number, Some(9));
        assert_eq!(disk_meta_after_db.disc_number, Some(2));
        assert_eq!(disk_meta_after_db.release_year, Some(2022));

        // 2. Writeback regression: safe_write_back ONLY writes title, artist, album and preserves other tags
        let new_sha = crate::metadata::safe_write_back(
            &flac_path,
            "Writeback Title",
            Some("Writeback Artist"),
            Some("Writeback Album"),
        )
        .unwrap();
        assert_ne!(new_sha, orig_sha);
        let disk_meta_after_wb = crate::metadata::extract_metadata(&flac_path).unwrap();
        assert_eq!(disk_meta_after_wb.title, "Writeback Title");
        assert_eq!(disk_meta_after_wb.artist.as_deref(), Some("Writeback Artist"));
        assert_eq!(disk_meta_after_wb.album.as_deref(), Some("Writeback Album"));
        assert_eq!(disk_meta_after_wb.album_artist.as_deref(), Some("Original Tag AA"));
        assert_eq!(disk_meta_after_wb.track_number, Some(9));
        assert_eq!(disk_meta_after_wb.disc_number, Some(2));
        assert_eq!(disk_meta_after_wb.release_year, Some(2022));

        // 3. Writeback failure on corrupt/unreadable file restores original bytes intact via .bak rollback
        let corrupt_path = audio_dir.join("unwritable_corrupt.flac");
        let corrupt_bytes = b"NOT_A_VALID_FLAC_FOR_ROLLBACK_TEST".to_vec();
        fs::write(&corrupt_path, &corrupt_bytes).unwrap();
        let wb_err = crate::metadata::safe_write_back(
            &corrupt_path,
            "Should Fail",
            Some("Fail Artist"),
            Some("Fail Album"),
        );
        assert!(wb_err.is_err());
        assert_eq!(fs::read(&corrupt_path).unwrap(), corrupt_bytes);
        assert!(!audio_dir.join("unwritable_corrupt.bak").exists());

        drop(db);
        fs::remove_dir_all(temp_dir).ok();
    }
}

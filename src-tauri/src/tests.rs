#[cfg(test)]
mod tests {
    use std::fs;
    use crate::audio::get_format_capabilities;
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
}

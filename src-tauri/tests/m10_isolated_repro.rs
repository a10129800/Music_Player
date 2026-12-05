use lofty::config::WriteOptions;
use lofty::ogg::{OggPictureStorage, VorbisComments};
use lofty::picture::{MimeType, Picture, PictureInformation, PictureType};
use lofty::tag::TagExt;
use music_studio_manager_lib::audio::flac::create_synthetic_stereo_flac;
use music_studio_manager_lib::db::Database;
use music_studio_manager_lib::scanner::scan_directory;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use uuid::Uuid;

struct TempIsolationSandbox {
    root: PathBuf,
    db_dir: PathBuf,
    music_dir: PathBuf,
}

impl TempIsolationSandbox {
    fn new(label: &str) -> Self {
        let base_tmp = std::env::temp_dir();
        let root = base_tmp.join(format!("msm_m10_repro_{}_{}", label, Uuid::new_v4()));
        let db_dir = root.join("db");
        let music_dir = root.join("music");
        fs::create_dir_all(&db_dir).expect("create temp db_dir");
        fs::create_dir_all(&music_dir).expect("create temp music_dir");

        let root_lower = root.to_string_lossy().to_lowercase();
        let base_lower = base_tmp.to_string_lossy().to_lowercase();
        assert!(
            root_lower.starts_with(&base_lower),
            "Isolation violation: temp root {:?} is not under temp_dir {:?}",
            root,
            base_tmp
        );
        assert!(
            !root_lower.contains("com.musicstudio.manager"),
            "Isolation violation: sandbox path must never touch production app dir"
        );

        Self {
            root,
            db_dir,
            music_dir,
        }
    }

    fn open_db(&self) -> Database {
        let db = Database::new(&self.db_dir).expect("Failed to open isolated SQLite DB");
        let db_path_str = db.db_path.to_string_lossy().to_lowercase();
        let db_dir_str = self.db_dir.to_string_lossy().to_lowercase();
        assert!(
            db_path_str.starts_with(&db_dir_str),
            "Isolation violation: DB opened outside sandbox: {:?}",
            db.db_path
        );
        assert!(
            !db_path_str.contains("com.musicstudio.manager"),
            "Isolation violation: DB must not touch %APPDATA% production DB"
        );
        db
    }
}

impl Drop for TempIsolationSandbox {
    fn drop(&mut self) {
        if self.root.exists() {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}

fn synthetic_png(payload: &[u8]) -> Vec<u8> {
    // Minimal synthetic PNG-signature + IHDR/IDAT-like distinct byte body (different lengths/bytes per version)
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(payload);
    bytes
}

fn write_synthetic_flac_with_cover(
    path: &Path,
    title: &str,
    artist: &str,
    album: &str,
    album_artist: &str,
    cover_png: Option<&[u8]>,
    mtime_offset_secs: u64,
) {
    create_synthetic_stereo_flac(path, 5).expect("create synthetic FLAC");

    // Ensure STREAMINFO is not marked last so lofty 0.21 can insert VorbisComments + PICTURE block cleanly
    let mut raw = fs::read(path).expect("read synthetic FLAC");
    assert!(raw.len() > 42 && &raw[0..4] == b"fLaC");
    raw[4] &= 0x7F;
    let padding_block = [0x81u8, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00];
    raw.splice(42..42, padding_block);
    fs::write(path, raw).expect("write padded FLAC");

    let mut vc = VorbisComments::default();
    vc.push("TITLE".to_string(), title.to_string());
    vc.push("ARTIST".to_string(), artist.to_string());
    vc.push("ALBUM".to_string(), album.to_string());
    vc.push("ALBUMARTIST".to_string(), album_artist.to_string());
    if let Some(png) = cover_png {
        let pic = Picture::new_unchecked(
            PictureType::CoverFront,
            Some(MimeType::Png),
            Some("Synthetic Cover".to_string()),
            png.to_vec(),
        );
        vc.insert_picture(
            pic,
            Some(PictureInformation {
                width: 1,
                height: 1,
                color_depth: 24,
                num_colors: 0,
            }),
        )
        .expect("attach synthetic PNG picture");
    }
    vc.save_to_path(path, WriteOptions::default())
        .expect("save VorbisComments and cover to synthetic FLAC");

    if mtime_offset_secs > 0 {
        let file = OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open FLAC to adjust mtime");
        let new_time = SystemTime::now() + Duration::from_secs(mtime_offset_secs);
        file.set_modified(new_time).expect("set synthetic mtime");
    }
}

#[test]
fn m10_isolated_cover_rescan_preserves_track_id_and_updates_db() {
    let sandbox = TempIsolationSandbox::new("cover");
    let db = sandbox.open_db();
    println!("[M10-ISO] db_path={:?}", db.db_path);
    println!("[M10-ISO] music_dir={:?}", sandbox.music_dir);

    let flac_path = sandbox.music_dir.join("01_synth_cover.flac");
    let cover_v1 = synthetic_png(b"SYNTH_COVER_VERSION_1_DATA");
    write_synthetic_flac_with_cover(
        &flac_path,
        "Synth Track 1",
        "Synth Artist",
        "M10 Cover Album",
        "Synth Artist",
        Some(&cover_v1),
        0,
    );

    let prog1 = scan_directory(&db, &sandbox.music_dir, false, false, None)
        .expect("initial scan in temp sandbox");
    assert_eq!(prog1.added_count, 1);

    let albums1 = db
        .get_albums_paged(None, None, None, 0, 50)
        .expect("list albums");
    assert_eq!(albums1.items.len(), 1);
    let track_id_initial = albums1.items[0]
        .representative_track_id
        .clone()
        .expect("representative_track_id must exist");

    let db_cover_v1 = db
        .get_track_cover(&track_id_initial)
        .expect("get cover v1")
        .expect("cover v1 should be present");
    assert!(db_cover_v1.starts_with("data:image/png;base64,"));

    // Replace synthetic FLAC with Cover v2 (distinct bytes, size, and bumped mtime so rescan triggers)
    let cover_v2 = synthetic_png(b"SYNTH_COVER_VERSION_2_UPDATED_LONGER_PAYLOAD");
    write_synthetic_flac_with_cover(
        &flac_path,
        "Synth Track 1",
        "Synth Artist",
        "M10 Cover Album",
        "Synth Artist",
        Some(&cover_v2),
        10,
    );

    let prog2 = scan_directory(&db, &sandbox.music_dir, false, false, None)
        .expect("rescan after cover update");
    assert_eq!(prog2.updated_count, 1);

    let albums2 = db
        .get_albums_paged(None, None, None, 0, 50)
        .expect("list albums after rescan");
    let track_id_after = albums2.items[0]
        .representative_track_id
        .clone()
        .expect("representative_track_id after rescan");

    // Key proof: SQLite track_id stays identical on rescan, so frontend caches keyed solely by trackId go stale
    assert_eq!(
        track_id_after, track_id_initial,
        "Rescanning modified file retains identical track_id"
    );

    let db_cover_v2 = db
        .get_track_cover(&track_id_after)
        .expect("get cover v2")
        .expect("cover v2 should be present");
    assert_ne!(
        db_cover_v2, db_cover_v1,
        "DB must contain updated Cover v2 after rescan"
    );

    let batch_map = db
        .get_track_covers_batch(std::slice::from_ref(&track_id_after))
        .expect("batch cover lookup");
    assert_eq!(
        batch_map.get(&track_id_after).and_then(|v| v.as_ref()),
        Some(&db_cover_v2)
    );
    println!(
        "[M10-ISO] track_id_preserved={} cover_v1_len={} cover_v2_len={}",
        track_id_after == track_id_initial,
        db_cover_v1.len(),
        db_cover_v2.len()
    );
}

#[test]
fn m10_isolated_album_update_delete_and_not_found() {
    let sandbox = TempIsolationSandbox::new("notfound");
    let db = sandbox.open_db();
    println!("[M10-ISO] db_path={:?}", db.db_path);
    println!("[M10-ISO] music_dir={:?}", sandbox.music_dir);

    let f1 = sandbox.music_dir.join("01_alpha.flac");
    let f2 = sandbox.music_dir.join("02_beta.flac");
    let cover = synthetic_png(b"SYNTH_ALBUM_ART");
    write_synthetic_flac_with_cover(
        &f1,
        "Alpha",
        "Artist M10",
        "Old Album Name",
        "Artist M10",
        Some(&cover),
        0,
    );
    write_synthetic_flac_with_cover(
        &f2,
        "Beta",
        "Artist M10",
        "Old Album Name",
        "Artist M10",
        Some(&cover),
        0,
    );

    let prog = scan_directory(&db, &sandbox.music_dir, false, false, None)
        .expect("scan synthetic album");
    assert_eq!(prog.added_count, 2);

    let old_albums = db.get_albums_paged(None, None, None, 0, 50).unwrap();
    assert_eq!(old_albums.items.len(), 1);
    let old_album_id = old_albums.items[0].album_id.clone();

    let old_detail = db
        .get_album_detail(&old_album_id)
        .unwrap()
        .expect("old album detail must exist");
    assert_eq!(old_detail.tracks.len(), 2);
    let t1_id = old_detail.tracks[0].id.clone();
    let t2_id = old_detail.tracks[1].id.clone();

    // 1. Update album metadata on both tracks -> old album_id becomes Not Found (None)
    for tr in &old_detail.tracks {
        db.update_track_metadata(
            &tr.id,
            &tr.title,
            tr.artist.as_deref(),
            Some("Renamed Album Name"),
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
        .expect("update album metadata");
    }

    assert!(
        db.get_album_detail(&old_album_id).unwrap().is_none(),
        "Old album_id must return None (Not Found) after album rename"
    );

    let new_albums = db.get_albums_paged(None, None, None, 0, 50).unwrap();
    assert_eq!(new_albums.items.len(), 1);
    let new_album_id = new_albums.items[0].album_id.clone();
    assert_ne!(new_album_id, old_album_id);

    // 2. Delete single track t2 from DB -> synthetic file stays untouched; get_tracks_by_ids skips t2
    db.delete_track(&t2_id).expect("delete t2 from DB");
    assert!(f2.exists(), "delete_track must never delete physical file");

    let fetched = db
        .get_tracks_by_ids(&[t1_id.clone(), t2_id.clone()], true)
        .expect("batch lookup with 1 deleted track");
    assert_eq!(fetched.len(), 1);
    assert_eq!(fetched[0].id, t1_id);

    let only_deleted = db
        .get_tracks_by_ids(&[t2_id.clone()], true)
        .expect("batch lookup for deleted track only");
    assert!(only_deleted.is_empty());

    let detail_after_one_del = db
        .get_album_detail(&new_album_id)
        .unwrap()
        .expect("album still exists with 1 track");
    assert_eq!(detail_after_one_del.tracks.len(), 1);

    // 3. Delete final track t1 -> querying new_album_id returns None (Not Found)
    db.delete_track(&t1_id).expect("delete t1 from DB");
    assert!(
        db.get_album_detail(&new_album_id).unwrap().is_none(),
        "Deleted album must return None (Not Found)"
    );
}

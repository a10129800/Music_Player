pub mod artist_queries;
pub mod library_queries;
pub mod restore;
pub mod schema;

use chrono::Local;
use rusqlite::{Connection, Result, params};
use std::fs;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use uuid::Uuid;

use crate::models::*;

pub struct DbConnGuard<'a>(MutexGuard<'a, Option<Connection>>);

impl Deref for DbConnGuard<'_> {
    type Target = Connection;

    fn deref(&self) -> &Self::Target {
        self.0
            .as_ref()
            .expect("DbConnGuard cannot be constructed when connection is None")
    }
}

impl DerefMut for DbConnGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0
            .as_mut()
            .expect("DbConnGuard cannot be constructed when connection is None")
    }
}

pub struct Database {
    pub(crate) conn: Mutex<Option<Connection>>,
    pub db_path: PathBuf,
    pub(crate) cache_epoch: AtomicU64,
    pub(crate) artist_cache: RwLock<Option<Arc<artist_queries::ArtistLibrarySnapshot>>>,
    pub(crate) artist_rebuild_mutex: Mutex<()>,
    #[cfg(test)]
    pub artist_projection_scan_count: AtomicUsize,
}

pub(crate) fn configure_sqlite_connection(conn: &Connection) -> Result<()> {
    // Enable foreign keys and WAL mode for reliability & performance
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;",
    )?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct TrackScanState {
    pub id: String,
    pub file_path: String,
    pub file_size: i64,
    pub file_modified_time_ms: Option<i64>,
    pub metadata_scanned_at: Option<String>,
}

fn track_select_sql(include_covers: bool) -> String {
    let cover_col = if include_covers {
        "t.cover_path"
    } else {
        "NULL AS cover_path"
    };
    format!(
        "SELECT t.id, t.title, t.artist, t.album, t.album_artist,
        t.track_number, t.track_total, t.disc_number, t.disc_total,
        t.release_year, t.release_date, t.duration_ms, t.file_path, t.file_size,
        t.file_modified_time_ms, t.metadata_scanned_at,
        t.sha256, t.format, t.sample_rate, t.bit_depth, t.channels, t.bitrate,
        t.material_type, t.source, t.license_type, t.license_url, t.license_proof,
        t.ai_tool, t.ai_prompt, t.ai_date, t.rating, t.notes, t.status,
        t.primary_version_id, t.waveform_data, {}, t.lyrics,
        t.play_count, t.last_played_at, t.created_at, t.updated_at,
        CASE WHEN f.track_id IS NOT NULL THEN 1 ELSE 0 END as is_fav
 FROM tracks t
 LEFT JOIN favorites f ON t.id = f.track_id",
        cover_col
    )
}

fn attach_tags_to_tracks(conn: &Connection, tracks: &mut [Track]) -> Result<()> {
    if tracks.is_empty() {
        return Ok(());
    }

    let mut tag_map: std::collections::HashMap<String, Vec<Tag>> =
        std::collections::HashMap::new();
    for chunk in tracks.chunks(500) {
        let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("?{}", i)).collect();
        let sql = format!(
            "SELECT tt.track_id, t.id, t.name, t.category, t.color, t.created_at
             FROM track_tags tt
             JOIN tags t ON tt.tag_id = t.id
             WHERE tt.track_id IN ({})
             ORDER BY t.category, t.name",
            placeholders.join(",")
        );
        let mut tag_stmt = conn.prepare(&sql)?;
        let params: Vec<&dyn rusqlite::ToSql> = chunk
            .iter()
            .map(|tr| &tr.id as &dyn rusqlite::ToSql)
            .collect();
        let rows = tag_stmt.query_map(params.as_slice(), |r| {
            Ok((
                r.get::<_, String>(0)?,
                Tag {
                    id: r.get(1)?,
                    name: r.get(2)?,
                    category: r.get(3)?,
                    color: r.get(4)?,
                    created_at: r.get(5)?,
                },
            ))
        })?;
        for row in rows {
            if let Ok((track_id, tag)) = row {
                tag_map.entry(track_id).or_default().push(tag);
            }
        }
    }

    for track in tracks.iter_mut() {
        if let Some(tags) = tag_map.remove(&track.id) {
            track.tags = tags;
        }
    }

    Ok(())
}

const TRACK_UPSERT_SQL: &str = "INSERT INTO tracks (
    id, title, artist, album, album_artist,
    track_number, track_total, disc_number, disc_total,
    release_year, release_date, duration_ms, file_path, file_size,
    file_modified_time_ms, metadata_scanned_at,
    sha256, format, sample_rate, bit_depth, channels, bitrate,
    material_type, source, license_type, license_url, license_proof,
    ai_tool, ai_prompt, ai_date, rating, notes, status,
    primary_version_id, waveform_data, cover_path, lyrics,
    play_count, last_played_at, created_at, updated_at
) VALUES (
    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
    ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26,
    ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38,
    ?39, ?40, ?41
)
ON CONFLICT(file_path) DO UPDATE SET
    title = excluded.title,
    artist = COALESCE(excluded.artist, tracks.artist),
    album = COALESCE(excluded.album, tracks.album),
    album_artist = CASE WHEN excluded.metadata_scanned_at IS NOT NULL THEN excluded.album_artist ELSE COALESCE(excluded.album_artist, tracks.album_artist) END,
    track_number = CASE WHEN excluded.metadata_scanned_at IS NOT NULL THEN excluded.track_number ELSE COALESCE(excluded.track_number, tracks.track_number) END,
    track_total = CASE WHEN excluded.metadata_scanned_at IS NOT NULL THEN excluded.track_total ELSE COALESCE(excluded.track_total, tracks.track_total) END,
    disc_number = CASE WHEN excluded.metadata_scanned_at IS NOT NULL THEN excluded.disc_number ELSE COALESCE(excluded.disc_number, tracks.disc_number) END,
    disc_total = CASE WHEN excluded.metadata_scanned_at IS NOT NULL THEN excluded.disc_total ELSE COALESCE(excluded.disc_total, tracks.disc_total) END,
    release_year = CASE WHEN excluded.metadata_scanned_at IS NOT NULL THEN excluded.release_year ELSE COALESCE(excluded.release_year, tracks.release_year) END,
    release_date = CASE WHEN excluded.metadata_scanned_at IS NOT NULL THEN excluded.release_date ELSE COALESCE(excluded.release_date, tracks.release_date) END,
    duration_ms = excluded.duration_ms,
    file_size = excluded.file_size,
    file_modified_time_ms = excluded.file_modified_time_ms,
    metadata_scanned_at = excluded.metadata_scanned_at,
    sha256 = excluded.sha256,
    format = excluded.format,
    sample_rate = excluded.sample_rate,
    bit_depth = excluded.bit_depth,
    channels = excluded.channels,
    bitrate = excluded.bitrate,
    waveform_data = COALESCE(excluded.waveform_data, tracks.waveform_data),
    cover_path = CASE WHEN excluded.metadata_scanned_at IS NOT NULL THEN excluded.cover_path ELSE COALESCE(excluded.cover_path, tracks.cover_path) END,
    status = excluded.status,
    updated_at = excluded.updated_at";

fn map_track_row(row: &rusqlite::Row<'_>) -> Result<Track> {
    let is_fav_val: i32 = row.get(41)?;
    Ok(Track {
        id: row.get(0)?,
        title: row.get(1)?,
        artist: row.get(2)?,
        album: row.get(3)?,
        album_artist: row.get(4)?,
        track_number: row.get(5)?,
        track_total: row.get(6)?,
        disc_number: row.get(7)?,
        disc_total: row.get(8)?,
        release_year: row.get(9)?,
        release_date: row.get(10)?,
        duration_ms: row.get(11)?,
        file_path: row.get(12)?,
        file_size: row.get(13)?,
        file_modified_time_ms: row.get(14)?,
        metadata_scanned_at: row.get(15)?,
        sha256: row.get(16)?,
        format: row.get(17)?,
        sample_rate: row.get(18)?,
        bit_depth: row.get(19)?,
        channels: row.get(20)?,
        bitrate: row.get(21)?,
        material_type: row.get(22)?,
        source: row.get(23)?,
        license_type: row.get(24)?,
        license_url: row.get(25)?,
        license_proof: row.get(26)?,
        ai_tool: row.get(27)?,
        ai_prompt: row.get(28)?,
        ai_date: row.get(29)?,
        rating: row.get(30)?,
        notes: row.get(31)?,
        status: row.get(32)?,
        primary_version_id: row.get(33)?,
        waveform_data: row.get(34)?,
        cover_path: row.get(35)?,
        lyrics: row.get(36)?,
        play_count: row.get(37)?,
        last_played_at: row.get(38)?,
        created_at: row.get(39)?,
        updated_at: row.get(40)?,
        tags: Vec::new(),
        is_favorite: is_fav_val == 1,
    })
}

fn execute_upsert_track(stmt: &mut rusqlite::Statement<'_>, track: &Track) -> Result<()> {
    stmt.execute(params![
        track.id,
        track.title,
        track.artist,
        track.album,
        track.album_artist,
        track.track_number,
        track.track_total,
        track.disc_number,
        track.disc_total,
        track.release_year,
        track.release_date,
        track.duration_ms,
        track.file_path,
        track.file_size,
        track.file_modified_time_ms,
        track.metadata_scanned_at,
        track.sha256,
        track.format,
        track.sample_rate,
        track.bit_depth,
        track.channels,
        track.bitrate,
        track.material_type,
        track.source,
        track.license_type,
        track.license_url,
        track.license_proof,
        track.ai_tool,
        track.ai_prompt,
        track.ai_date,
        track.rating,
        track.notes,
        track.status,
        track.primary_version_id,
        track.waveform_data,
        track.cover_path,
        track.lyrics,
        track.play_count,
        track.last_played_at,
        track.created_at,
        track.updated_at,
    ])?;
    Ok(())
}

impl Database {
    pub fn new(data_dir: &Path) -> Result<Self> {
        Self::new_with_migration_hook(data_dir, |_| Ok(()))
    }

    pub fn new_with_migration_hook<F>(data_dir: &Path, before_commit_hook: F) -> Result<Self>
    where
        F: FnOnce(&rusqlite::Transaction<'_>) -> std::result::Result<(), String>,
    {
        fs::create_dir_all(data_dir).ok();
        let db_path = data_dir.join("music_studio.db");
        let mut conn = Connection::open(&db_path)?;

        configure_sqlite_connection(&conn)?;

        schema::initialize_and_migrate_with_hook(&mut conn, before_commit_hook).map_err(|msg| {
            rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(1), Some(msg))
        })?;

        let db = Database {
            conn: Mutex::new(Some(conn)),
            db_path,
            cache_epoch: AtomicU64::new(0),
            artist_cache: RwLock::new(None),
            artist_rebuild_mutex: Mutex::new(()),
            #[cfg(test)]
            artist_projection_scan_count: AtomicUsize::new(0),
        };

        db.seed_defaults()?;
        Ok(db)
    }

    pub fn lock_conn(&self) -> Result<DbConnGuard<'_>> {
        let guard = self.conn.lock().unwrap();
        if guard.is_none() {
            return Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ABORT),
                Some(
                    "Database connection is unavailable after a failed restore/recovery; pre_restore_backup.db is preserved on disk."
                        .to_string(),
                ),
            ));
        }
        Ok(DbConnGuard(guard))
    }

    pub fn is_connection_available(&self) -> bool {
        self.conn.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn restore_from_backup(
        &self,
        backup_path: &Path,
        snapshot_dir: &Path,
    ) -> std::result::Result<String, String> {
        restore::restore_from_backup_with_hooks(
            self,
            backup_path,
            snapshot_dir,
            restore::RestoreHooks::default(),
        )
    }

    fn seed_defaults(&self) -> Result<()> {
        let conn = self.lock_conn()?;

        // Seed default tags if empty
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM tags", [], |r| r.get(0))?;
        if count == 0 {
            let default_tags = vec![
                ("激昂", "Emotion", "#ef4444"),
                ("歡樂", "Emotion", "#f59e0b"),
                ("抒情", "Emotion", "#3b82f6"),
                ("懸疑", "Emotion", "#8b5cf6"),
                ("悲傷", "Emotion", "#64748b"),
                ("史詩", "Emotion", "#ec4899"),
                ("放鬆", "Emotion", "#10b981"),
                ("遊戲背景", "Scene", "#06b6d4"),
                ("戰鬥激鬥", "Scene", "#dc2626"),
                ("轉場過場", "Scene", "#f97316"),
                ("Vlog 襯樂", "Scene", "#84cc16"),
                ("恐怖氛圍", "Scene", "#475569"),
                ("流行", "Genre", "#6366f1"),
                ("搖滾", "Genre", "#e11d48"),
                ("電子 EDM", "Genre", "#0ea5e9"),
                ("古典交響", "Genre", "#d97706"),
                ("嘻哈饒舌", "Genre", "#a855f7"),
                ("氛圍環境", "Genre", "#14b8a6"),
                ("8-Bit 像素", "Genre", "#f43f5e"),
                ("Suno AI", "Custom", "#10b981"),
                ("Udio AI", "Custom", "#6366f1"),
                ("精選素材", "Custom", "#eab308"),
            ];

            let now = Local::now().to_rfc3339();
            for (name, category, color) in default_tags {
                let id = Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT OR IGNORE INTO tags (id, name, category, color, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, name, category, color, now],
                )?;
            }
        }

        // Seed default workspaces if empty
        let ws_count: i64 = conn.query_row("SELECT COUNT(*) FROM workspaces", [], |r| r.get(0))?;
        if ws_count == 0 {
            let now = Local::now().to_rfc3339();
            let default_columns = serde_json::json!([
                {"key": "title", "title": "名稱", "visible": true, "width": 260},
                {"key": "artist", "title": "作者/歌手", "visible": true, "width": 160},
                {"key": "duration_ms", "title": "時長", "visible": true, "width": 90},
                {"key": "material_type", "title": "素材類型", "visible": true, "width": 110},
                {"key": "source", "title": "來源", "visible": true, "width": 110},
                {"key": "format", "title": "格式", "visible": true, "width": 80},
                {"key": "rating", "title": "評分", "visible": true, "width": 110},
                {"key": "status", "title": "狀態", "visible": true, "width": 90}
            ])
            .to_string();

            conn.execute(
                "INSERT INTO workspaces (id, name, icon, view_mode, columns_json, is_default, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    Uuid::new_v4().to_string(),
                    "標準音樂庫",
                    "ListMusic",
                    "list",
                    default_columns,
                    1,
                    now
                ],
            )?;

            let grid_columns = serde_json::json!([
                {"key": "title", "title": "名稱", "visible": true, "width": 200},
                {"key": "artist", "title": "作者", "visible": true, "width": 160}
            ])
            .to_string();

            conn.execute(
                "INSERT INTO workspaces (id, name, icon, view_mode, columns_json, is_default, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    Uuid::new_v4().to_string(),
                    "網格封面瀏覽",
                    "LayoutGrid",
                    "grid",
                    grid_columns,
                    0,
                    now
                ],
            )?;
        }

        Ok(())
    }

    // Track operations
    pub fn get_tracks(
        &self,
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
    ) -> Result<Vec<Track>> {
        let conn = self.lock_conn()?;

        let mut query = track_select_sql(true);

        let mut query_params: Vec<rusqlite::types::Value> = Vec::new();

        let has_playlist = playlist_id
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if has_playlist {
            query.push_str(" JOIN playlist_tracks pt ON t.id = pt.track_id AND pt.playlist_id = ?");
            query_params.push(playlist_id.as_deref().unwrap().trim().to_string().into());
        }

        query.push_str(" WHERE 1=1");

        if let Some(kw) = keyword {
            if !kw.trim().is_empty() {
                let pattern = format!("%{}%", kw.trim());
                query.push_str(" AND (t.title LIKE ? OR t.artist LIKE ? OR t.album LIKE ? OR t.file_path LIKE ? OR t.notes LIKE ?)");
                query_params.push(pattern.clone().into());
                query_params.push(pattern.clone().into());
                query_params.push(pattern.clone().into());
                query_params.push(pattern.clone().into());
                query_params.push(pattern.into());
            }
        }

        if let Some(mt) = material_type {
            if !mt.is_empty() && mt != "全部" {
                query.push_str(" AND t.material_type = ?");
                query_params.push(mt.into());
            }
        }

        if let Some(src) = source {
            if !src.is_empty() && src != "全部" {
                query.push_str(" AND t.source = ?");
                query_params.push(src.into());
            }
        }

        if let Some(fmt) = format {
            if !fmt.is_empty() && fmt != "全部" {
                query.push_str(" AND t.format = ?");
                query_params.push(fmt.into());
            }
        }

        if let Some(st) = status {
            if !st.is_empty() && st != "全部" {
                query.push_str(" AND t.status = ?");
                query_params.push(st.into());
            }
        }

        if let Some(tid) = tag_id {
            if !tid.trim().is_empty() {
                query.push_str(" AND EXISTS (SELECT 1 FROM track_tags tt WHERE tt.track_id = t.id AND tt.tag_id = ?)");
                query_params.push(tid.trim().to_string().into());
            }
        }

        if let Some(fav) = favorite_only {
            if fav {
                query.push_str(" AND f.track_id IS NOT NULL");
            }
        }

        // Sorting
        let sort_column = match sort_by.as_deref() {
            Some("position") if has_playlist => "pt.position",
            Some("title") => "t.title COLLATE NOCASE",
            Some("artist") => "t.artist COLLATE NOCASE",
            Some("duration_ms") => "t.duration_ms",
            Some("file_size") => "t.file_size",
            Some("rating") => "t.rating",
            Some("play_count") => "t.play_count",
            Some("created_at") => "t.created_at",
            _ => {
                if has_playlist {
                    "pt.position"
                } else {
                    "t.created_at"
                }
            }
        };

        let default_asc = has_playlist && sort_by.as_deref() != Some("created_at");
        let direction = if sort_asc.unwrap_or(default_asc) {
            "ASC"
        } else {
            "DESC"
        };
        query.push_str(&format!(" ORDER BY {} {}", sort_column, direction));

        let mut stmt = conn.prepare(&query)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> = query_params
            .iter()
            .map(|v| v as &dyn rusqlite::ToSql)
            .collect();

        let track_rows = stmt.query_map(param_refs.as_slice(), map_track_row)?;

        let mut tracks = Vec::new();
        for r in track_rows {
            tracks.push(r?);
        }

        if tracks.is_empty() {
            return Ok(tracks);
        }

        // Batch fetch tags to eliminate N+1 queries
        attach_tags_to_tracks(&conn, &mut tracks)?;

        Ok(tracks)
    }

    /// Fetches full `Track` records exclusively for the specified `track_ids` (chunked by 500),
    /// deduplicating repeated IDs by first appearance and preserving the input order.
    /// Missing IDs are skipped cleanly without failing the batch.
    pub fn get_tracks_by_ids(
        &self,
        track_ids: &[String],
        include_covers: bool,
    ) -> Result<Vec<Track>> {
        if track_ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut seen = std::collections::HashSet::with_capacity(track_ids.len());
        let mut ordered_ids: Vec<&str> = Vec::with_capacity(track_ids.len());
        for id in track_ids {
            if seen.insert(id.as_str()) {
                ordered_ids.push(id.as_str());
            }
        }

        let conn = self.lock_conn()?;
        let select_base = track_select_sql(include_covers);
        let mut fetched_tracks = Vec::with_capacity(ordered_ids.len());

        for chunk in ordered_ids.chunks(500) {
            let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("?{}", i)).collect();
            let sql = format!("{} WHERE t.id IN ({})", select_base, placeholders.join(","));
            let mut stmt = conn.prepare(&sql)?;
            let param_refs: Vec<&dyn rusqlite::ToSql> =
                chunk.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
            let rows = stmt.query_map(param_refs.as_slice(), map_track_row)?;
            for r in rows {
                fetched_tracks.push(r?);
            }
        }

        attach_tags_to_tracks(&conn, &mut fetched_tracks)?;

        let mut track_map: std::collections::HashMap<String, Track> = fetched_tracks
            .into_iter()
            .map(|track| (track.id.clone(), track))
            .collect();

        let mut ordered_tracks = Vec::with_capacity(ordered_ids.len());
        for id in ordered_ids {
            if let Some(track) = track_map.remove(id) {
                ordered_tracks.push(track);
            }
        }

        Ok(ordered_tracks)
    }

    pub fn insert_or_update_track(&self, track: &Track) -> Result<()> {
        {
            let conn = self.lock_conn()?;
            {
                let mut stmt = conn.prepare(TRACK_UPSERT_SQL)?;
                execute_upsert_track(&mut stmt, track)?;
            }

            // Attach tags if specified
            for tag in &track.tags {
                conn.execute(
                    "INSERT OR IGNORE INTO track_tags (track_id, tag_id) VALUES (?1, ?2)",
                    params![track.id, tag.id],
                )?;
            }
        }

        self.invalidate_library_cache();
        Ok(())
    }

    /// Transactionally insert a batch of tracks. If an error occurs, the batch is rolled back completely.
    pub fn insert_tracks_batch(&self, tracks: &[Track]) -> Result<()> {
        if tracks.is_empty() {
            return Ok(());
        }
        {
            let mut conn = self.lock_conn()?;
            let tx = conn.transaction()?;
            {
                let mut stmt = tx.prepare(TRACK_UPSERT_SQL)?;
                for track in tracks {
                    execute_upsert_track(&mut stmt, track)?;
                }
            }
            tx.commit()?;
        }
        self.invalidate_library_cache();
        Ok(())
    }

    /// Fetch lightweight fingerprint/scan state for all tracks keyed by `file_path`.
    pub fn get_track_scan_states(
        &self,
    ) -> Result<std::collections::HashMap<String, TrackScanState>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, file_path, file_size, file_modified_time_ms, metadata_scanned_at FROM tracks",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TrackScanState {
                id: r.get(0)?,
                file_path: r.get(1)?,
                file_size: r.get(2)?,
                file_modified_time_ms: r.get(3)?,
                metadata_scanned_at: r.get(4)?,
            })
        })?;
        let mut map = std::collections::HashMap::new();
        for row in rows {
            let state = row?;
            map.insert(state.file_path.clone(), state);
        }
        Ok(map)
    }

    pub fn update_track_metadata(
        &self,
        id: &str,
        title: &str,
        artist: Option<&str>,
        album: Option<&str>,
        material_type: &str,
        source: &str,
        license_type: &str,
        license_url: Option<&str>,
        license_proof: Option<&str>,
        ai_tool: Option<&str>,
        ai_prompt: Option<&str>,
        ai_date: Option<&str>,
        rating: i32,
        notes: Option<&str>,
    ) -> Result<()> {
        let album_patch = match album {
            Some(val) => MetadataFieldPatch::Set(val.to_string()),
            None => MetadataFieldPatch::Clear,
        };
        let patch = TrackMetadataPatch {
            album: album_patch,
            album_artist: MetadataFieldPatch::Keep,
            track_number: MetadataFieldPatch::Keep,
            disc_number: MetadataFieldPatch::Keep,
            release_year: MetadataFieldPatch::Keep,
        };
        let conn = self.lock_conn()?;
        Self::execute_track_metadata_patch(
            &conn,
            id,
            title,
            artist,
            &patch,
            material_type,
            source,
            license_type,
            license_url,
            license_proof,
            ai_tool,
            ai_prompt,
            ai_date,
            rating,
            notes,
            true,
        )?;
        drop(conn);
        self.invalidate_library_cache();
        Ok(())
    }

    pub fn update_track_metadata_with_patch(
        &self,
        id: &str,
        title: &str,
        artist: Option<&str>,
        patch: &TrackMetadataPatch,
        material_type: &str,
        source: &str,
        license_type: &str,
        license_url: Option<&str>,
        license_proof: Option<&str>,
        ai_tool: Option<&str>,
        ai_prompt: Option<&str>,
        ai_date: Option<&str>,
        rating: i32,
        notes: Option<&str>,
    ) -> std::result::Result<Track, String> {
        let trimmed_title = title.trim();
        if trimmed_title.is_empty() {
            return Err("Title cannot be empty".to_string());
        }

        let validated_patch = TrackMetadataPatch {
            album: Self::validate_text_patch("album", &patch.album)?,
            album_artist: Self::validate_text_patch("album_artist", &patch.album_artist)?,
            track_number: Self::validate_positive_int_patch("track_number", &patch.track_number)?,
            disc_number: Self::validate_positive_int_patch("disc_number", &patch.disc_number)?,
            release_year: Self::validate_positive_int_patch("release_year", &patch.release_year)?,
        };

        {
            let conn = self.lock_conn().map_err(|e| e.to_string())?;
            let changed = Self::execute_track_metadata_patch(
                &conn,
                id,
                trimmed_title,
                artist,
                &validated_patch,
                material_type,
                source,
                license_type,
                license_url,
                license_proof,
                ai_tool,
                ai_prompt,
                ai_date,
                rating,
                notes,
                false,
            )
            .map_err(|e| e.to_string())?;
            if changed == 0 {
                return Err(format!("Track not found: {}", id));
            }
        }

        self.invalidate_library_cache();
        self.get_track_by_id(id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Track not found after update: {}", id))
    }

    fn validate_text_patch(
        field_name: &str,
        patch: &MetadataFieldPatch<String>,
    ) -> std::result::Result<MetadataFieldPatch<String>, String> {
        match patch {
            MetadataFieldPatch::Keep => Ok(MetadataFieldPatch::Keep),
            MetadataFieldPatch::Clear => Ok(MetadataFieldPatch::Clear),
            MetadataFieldPatch::Set(raw) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    Err(format!(
                        "{} cannot be set to an empty or whitespace-only string; use Clear instead",
                        field_name
                    ))
                } else {
                    Ok(MetadataFieldPatch::Set(trimmed.to_string()))
                }
            }
        }
    }

    fn validate_positive_int_patch(
        field_name: &str,
        patch: &MetadataFieldPatch<u32>,
    ) -> std::result::Result<MetadataFieldPatch<u32>, String> {
        match patch {
            MetadataFieldPatch::Keep => Ok(MetadataFieldPatch::Keep),
            MetadataFieldPatch::Clear => Ok(MetadataFieldPatch::Clear),
            MetadataFieldPatch::Set(v) => {
                if *v == 0 {
                    Err(format!("{} must be a positive integer (>= 1)", field_name))
                } else {
                    Ok(MetadataFieldPatch::Set(*v))
                }
            }
        }
    }

    fn unpack_text_patch(patch: &MetadataFieldPatch<String>) -> (i32, Option<&str>) {
        match patch {
            MetadataFieldPatch::Keep => (0, None),
            MetadataFieldPatch::Clear => (1, None),
            MetadataFieldPatch::Set(val) => (2, Some(val.as_str())),
        }
    }

    fn unpack_int_patch(patch: &MetadataFieldPatch<u32>) -> (i32, Option<u32>) {
        match patch {
            MetadataFieldPatch::Keep => (0, None),
            MetadataFieldPatch::Clear => (1, None),
            MetadataFieldPatch::Set(val) => (2, Some(*val)),
        }
    }

    fn execute_track_metadata_patch(
        conn: &Connection,
        id: &str,
        title: &str,
        artist: Option<&str>,
        patch: &TrackMetadataPatch,
        material_type: &str,
        source: &str,
        license_type: &str,
        license_url: Option<&str>,
        license_proof: Option<&str>,
        ai_tool: Option<&str>,
        ai_prompt: Option<&str>,
        ai_date: Option<&str>,
        rating: i32,
        notes: Option<&str>,
        _legacy_mode: bool,
    ) -> Result<usize> {
        let now = Local::now().to_rfc3339();
        let (album_mode, album_val) = Self::unpack_text_patch(&patch.album);
        let (album_artist_mode, album_artist_val) = Self::unpack_text_patch(&patch.album_artist);
        let (track_num_mode, track_num_val) = Self::unpack_int_patch(&patch.track_number);
        let (disc_num_mode, disc_num_val) = Self::unpack_int_patch(&patch.disc_number);
        let (release_year_mode, release_year_val) = Self::unpack_int_patch(&patch.release_year);

        conn.execute(
            "UPDATE tracks SET
                title = ?1,
                artist = ?2,
                album = CASE ?3 WHEN 0 THEN album WHEN 1 THEN NULL ELSE ?4 END,
                album_artist = CASE ?5 WHEN 0 THEN album_artist WHEN 1 THEN NULL ELSE ?6 END,
                track_number = CASE ?7 WHEN 0 THEN track_number WHEN 1 THEN NULL ELSE ?8 END,
                disc_number = CASE ?9 WHEN 0 THEN disc_number WHEN 1 THEN NULL ELSE ?10 END,
                release_year = CASE ?11 WHEN 0 THEN release_year WHEN 1 THEN NULL ELSE ?12 END,
                material_type = ?13,
                source = ?14,
                license_type = ?15,
                license_url = ?16,
                license_proof = ?17,
                ai_tool = ?18,
                ai_prompt = ?19,
                ai_date = ?20,
                rating = ?21,
                notes = ?22,
                updated_at = ?23
             WHERE id = ?24",
            params![
                title,
                artist,
                album_mode,
                album_val,
                album_artist_mode,
                album_artist_val,
                track_num_mode,
                track_num_val,
                disc_num_mode,
                disc_num_val,
                release_year_mode,
                release_year_val,
                material_type,
                source,
                license_type,
                license_url,
                license_proof,
                ai_tool,
                ai_prompt,
                ai_date,
                rating,
                notes,
                now,
                id
            ],
        )
    }

    pub fn get_track_by_id(&self, id: &str) -> Result<Option<Track>> {
        let conn = self.lock_conn()?;
        let query = format!("{} WHERE t.id = ?1", track_select_sql(true));
        let mut stmt = conn.prepare(&query)?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            let mut track = map_track_row(row)?;
            let mut tag_stmt = conn.prepare(
                "SELECT t.id, t.name, t.category, t.color, t.created_at
                 FROM track_tags tt
                 JOIN tags t ON tt.tag_id = t.id
                 WHERE tt.track_id = ?1
                 ORDER BY t.category, t.name",
            )?;
            let tag_rows = tag_stmt.query_map(params![id], |r| {
                Ok(Tag {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    category: r.get(2)?,
                    color: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })?;
            for tag in tag_rows {
                track.tags.push(tag?);
            }
            Ok(Some(track))
        } else {
            Ok(None)
        }
    }

    pub fn update_track_waveform(&self, id: &str, waveform_data: Option<&str>) -> Result<()> {
        let conn = self.lock_conn()?;
        let now = Local::now().to_rfc3339();
        conn.execute(
            "UPDATE tracks SET waveform_data = ?1, updated_at = ?2 WHERE id = ?3",
            params![waveform_data, now, id],
        )?;
        Ok(())
    }

    pub fn delete_track(&self, id: &str) -> Result<()> {
        {
            let conn = self.lock_conn()?;
            // Notice: Only deletes record from DB, does NOT delete physical file!
            conn.execute("DELETE FROM tracks WHERE id = ?1", params![id])?;
        }
        self.invalidate_library_cache();
        Ok(())
    }

    pub fn set_favorite(&self, track_id: &str, is_favorite: bool) -> Result<()> {
        let conn = self.lock_conn()?;
        if is_favorite {
            let now = Local::now().to_rfc3339();
            conn.execute(
                "INSERT OR IGNORE INTO favorites (track_id, added_at) VALUES (?1, ?2)",
                params![track_id, now],
            )?;
        } else {
            conn.execute(
                "DELETE FROM favorites WHERE track_id = ?1",
                params![track_id],
            )?;
        }
        Ok(())
    }

    pub fn record_playback(
        &self,
        track_id: &str,
        duration_played_ms: i64,
        completed: bool,
    ) -> Result<()> {
        let conn = self.lock_conn()?;
        let now = Local::now().to_rfc3339();
        let id = Uuid::new_v4().to_string();

        conn.execute(
            "INSERT INTO play_history (id, track_id, played_at, duration_played_ms, completed)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                track_id,
                now,
                duration_played_ms,
                if completed { 1 } else { 0 }
            ],
        )?;

        conn.execute(
            "UPDATE tracks SET play_count = play_count + 1, last_played_at = ?1 WHERE id = ?2",
            params![now, track_id],
        )?;

        Ok(())
    }

    // Tag operations
    pub fn get_tags(&self) -> Result<Vec<Tag>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, category, color, created_at FROM tags ORDER BY category, name",
        )?;
        let tags = stmt
            .query_map([], |r| {
                Ok(Tag {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    category: r.get(2)?,
                    color: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(tags)
    }

    pub fn create_tag(&self, name: &str, category: &str, color: &str) -> Result<Tag> {
        let conn = self.lock_conn()?;
        let id = Uuid::new_v4().to_string();
        let now = Local::now().to_rfc3339();
        conn.execute(
            "INSERT INTO tags (id, name, category, color, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, name, category, color, now],
        )?;
        Ok(Tag {
            id,
            name: name.to_string(),
            category: category.to_string(),
            color: color.to_string(),
            created_at: now,
        })
    }

    pub fn update_tag(&self, id: &str, name: &str, category: &str, color: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE tags SET name = ?1, category = ?2, color = ?3 WHERE id = ?4",
            params![name, category, color, id],
        )?;
        Ok(())
    }

    pub fn delete_tag(&self, id: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM tags WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn assign_tag(&self, track_id: &str, tag_id: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT OR IGNORE INTO track_tags (track_id, tag_id) VALUES (?1, ?2)",
            params![track_id, tag_id],
        )?;
        Ok(())
    }

    pub fn remove_tag(&self, track_id: &str, tag_id: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "DELETE FROM track_tags WHERE track_id = ?1 AND tag_id = ?2",
            params![track_id, tag_id],
        )?;
        Ok(())
    }

    // Playlist operations
    pub fn get_playlists(&self) -> Result<Vec<Playlist>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT p.id, p.name, p.description, p.is_smart, p.rules_json, p.cover_path,
                    p.created_at, p.updated_at, COUNT(pt.track_id) as cnt
             FROM playlists p
             LEFT JOIN playlist_tracks pt ON p.id = pt.playlist_id
             GROUP BY p.id
             ORDER BY p.name COLLATE NOCASE",
        )?;

        let playlists = stmt
            .query_map([], |r| {
                let is_smart_val: i32 = r.get(3)?;
                Ok(Playlist {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    is_smart: is_smart_val == 1,
                    rules_json: r.get(4)?,
                    cover_path: r.get(5)?,
                    created_at: r.get(6)?,
                    updated_at: r.get(7)?,
                    track_count: r.get(8)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(playlists)
    }

    pub fn create_playlist(&self, name: &str, description: Option<&str>) -> Result<Playlist> {
        let conn = self.lock_conn()?;
        let id = Uuid::new_v4().to_string();
        let now = Local::now().to_rfc3339();
        conn.execute(
            "INSERT INTO playlists (id, name, description, is_smart, created_at, updated_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?5)",
            params![id, name, description, now, now],
        )?;
        Ok(Playlist {
            id,
            name: name.to_string(),
            description: description.map(|s| s.to_string()),
            is_smart: false,
            rules_json: None,
            cover_path: None,
            track_count: 0,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn delete_playlist(&self, id: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn add_tracks_to_playlist(&self, playlist_id: &str, track_ids: &[String]) -> Result<usize> {
        if track_ids.is_empty() {
            return Ok(0);
        }
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction()?;
        let mut pos: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position), 0) FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )?;
        let now = Local::now().to_rfc3339();
        let mut added_count = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position, added_at)
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for tid in track_ids {
                pos += 1;
                let rows = stmt.execute(params![playlist_id, tid, pos, now])?;
                if rows > 0 {
                    added_count += 1;
                }
            }
        }
        tx.commit()?;
        Ok(added_count)
    }

    pub fn add_track_to_playlist(&self, playlist_id: &str, track_id: &str) -> Result<()> {
        self.add_tracks_to_playlist(playlist_id, &[track_id.to_string()])?;
        Ok(())
    }

    pub fn remove_track_from_playlist(&self, playlist_id: &str, track_id: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
            params![playlist_id, track_id],
        )?;
        Ok(())
    }

    // Version management
    pub fn get_track_versions(&self, track_id: &str) -> Result<Vec<TrackVersion>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, track_id, version_type, version_name, file_path, sha256, notes, is_primary, created_at
             FROM track_versions WHERE track_id = ?1 ORDER BY created_at DESC",
        )?;
        let versions = stmt
            .query_map(params![track_id], |r| {
                let is_primary_val: i32 = r.get(7)?;
                Ok(TrackVersion {
                    id: r.get(0)?,
                    track_id: r.get(1)?,
                    version_type: r.get(2)?,
                    version_name: r.get(3)?,
                    file_path: r.get(4)?,
                    sha256: r.get(5)?,
                    notes: r.get(6)?,
                    is_primary: is_primary_val == 1,
                    created_at: r.get(8)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(versions)
    }

    pub fn add_track_version(
        &self,
        track_id: &str,
        version_type: &str,
        version_name: &str,
        file_path: &str,
        sha256: &str,
        notes: Option<&str>,
        is_primary: bool,
    ) -> Result<TrackVersion> {
        let conn = self.lock_conn()?;
        let id = Uuid::new_v4().to_string();
        let now = Local::now().to_rfc3339();

        if is_primary {
            conn.execute(
                "UPDATE track_versions SET is_primary = 0 WHERE track_id = ?1",
                params![track_id],
            )?;
        }

        conn.execute(
            "INSERT INTO track_versions (id, track_id, version_type, version_name, file_path, sha256, notes, is_primary, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, track_id, version_type, version_name, file_path, sha256, notes, if is_primary { 1 } else { 0 }, now],
        )?;

        if is_primary {
            conn.execute(
                "UPDATE tracks SET primary_version_id = ?1 WHERE id = ?2",
                params![id, track_id],
            )?;
        }

        Ok(TrackVersion {
            id,
            track_id: track_id.to_string(),
            version_type: version_type.to_string(),
            version_name: version_name.to_string(),
            file_path: file_path.to_string(),
            sha256: sha256.to_string(),
            notes: notes.map(|s| s.to_string()),
            is_primary,
            created_at: now,
        })
    }

    // Project usages
    pub fn get_project_usages(&self, track_id: &str) -> Result<Vec<ProjectUsage>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, track_id, project_name, project_role, usage_date, notes
             FROM project_usages WHERE track_id = ?1 ORDER BY usage_date DESC",
        )?;
        let usages = stmt
            .query_map(params![track_id], |r| {
                Ok(ProjectUsage {
                    id: r.get(0)?,
                    track_id: r.get(1)?,
                    project_name: r.get(2)?,
                    project_role: r.get(3)?,
                    usage_date: r.get(4)?,
                    notes: r.get(5)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(usages)
    }

    pub fn add_project_usage(
        &self,
        track_id: &str,
        project_name: &str,
        project_role: Option<&str>,
        notes: Option<&str>,
    ) -> Result<ProjectUsage> {
        let conn = self.lock_conn()?;
        let id = Uuid::new_v4().to_string();
        let now = Local::now().to_rfc3339();

        conn.execute(
            "INSERT INTO project_usages (id, track_id, project_name, project_role, usage_date, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, track_id, project_name, project_role, now, notes],
        )?;

        Ok(ProjectUsage {
            id,
            track_id: track_id.to_string(),
            project_name: project_name.to_string(),
            project_role: project_role.map(|s| s.to_string()),
            usage_date: now,
            notes: notes.map(|s| s.to_string()),
        })
    }

    // Workspaces
    pub fn get_workspaces(&self) -> Result<Vec<WorkspaceConfig>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, icon, view_mode, columns_json, sort_json, filters_json, is_default, created_at
             FROM workspaces ORDER BY created_at ASC",
        )?;
        let ws = stmt
            .query_map([], |r| {
                let is_def_val: i32 = r.get(7)?;
                Ok(WorkspaceConfig {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    icon: r.get(2)?,
                    view_mode: r.get(3)?,
                    columns_json: r.get(4)?,
                    sort_json: r.get(5)?,
                    filters_json: r.get(6)?,
                    is_default: is_def_val == 1,
                    created_at: r.get(8)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(ws)
    }

    // Scan folders
    pub fn get_scan_folders(&self) -> Result<Vec<ScanFolder>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, folder_path, is_recursive, last_scanned_at, file_count, enabled
             FROM scan_folders ORDER BY folder_path ASC",
        )?;
        let folders = stmt
            .query_map([], |r| {
                let rec_val: i32 = r.get(2)?;
                let en_val: i32 = r.get(5)?;
                Ok(ScanFolder {
                    id: r.get(0)?,
                    folder_path: r.get(1)?,
                    is_recursive: rec_val == 1,
                    last_scanned_at: r.get(3)?,
                    file_count: r.get(4)?,
                    enabled: en_val == 1,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(folders)
    }

    pub fn add_scan_folder(&self, folder_path: &str, is_recursive: bool) -> Result<ScanFolder> {
        let conn = self.lock_conn()?;
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT OR REPLACE INTO scan_folders (id, folder_path, is_recursive, file_count, enabled)
             VALUES (?1, ?2, ?3, 0, 1)",
            params![id, folder_path, if is_recursive { 1 } else { 0 }],
        )?;
        Ok(ScanFolder {
            id,
            folder_path: folder_path.to_string(),
            is_recursive,
            last_scanned_at: None,
            file_count: 0,
            enabled: true,
        })
    }

    pub fn delete_scan_folder(&self, id: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM scan_folders WHERE id = ?1", params![id])?;
        Ok(())
    }

    // Backup records
    pub fn get_backup_records(&self) -> Result<Vec<BackupRecord>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, backup_path, backup_type, track_count, size_bytes, sha256, created_at
             FROM backup_records ORDER BY created_at DESC",
        )?;
        let records = stmt
            .query_map([], |r| {
                Ok(BackupRecord {
                    id: r.get(0)?,
                    backup_path: r.get(1)?,
                    backup_type: r.get(2)?,
                    track_count: r.get(3)?,
                    size_bytes: r.get(4)?,
                    sha256: r.get(5)?,
                    created_at: r.get(6)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(records)
    }

    pub fn add_backup_record(
        &self,
        backup_path: &str,
        backup_type: &str,
        track_count: i64,
        size_bytes: i64,
        sha256: Option<&str>,
    ) -> Result<BackupRecord> {
        let conn = self.lock_conn()?;
        let id = Uuid::new_v4().to_string();
        let now = Local::now().to_rfc3339();
        conn.execute(
            "INSERT INTO backup_records (id, backup_path, backup_type, track_count, size_bytes, sha256, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, backup_path, backup_type, track_count, size_bytes, sha256, now],
        )?;
        Ok(BackupRecord {
            id,
            backup_path: backup_path.to_string(),
            backup_type: backup_type.to_string(),
            track_count,
            size_bytes,
            sha256: sha256.map(|s| s.to_string()),
            created_at: now,
        })
    }

    // Library statistics
    pub fn get_stats(&self) -> Result<LibraryStats> {
        let conn = self.lock_conn()?;

        let (total_tracks, total_duration_ms, total_size_bytes): (i64, i64, i64) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0), COALESCE(SUM(file_size), 0) FROM tracks",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;

        let total_favorites: i64 =
            conn.query_row("SELECT COUNT(*) FROM favorites", [], |r| r.get(0))?;
        let total_playlists: i64 =
            conn.query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0))?;
        let missing_files_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tracks WHERE status = 'missing'",
            [],
            |r| r.get(0),
        )?;

        // Material distribution
        let mut mat_stmt = conn.prepare("SELECT material_type, COUNT(*) FROM tracks GROUP BY material_type ORDER BY COUNT(*) DESC")?;
        let material_type_distribution = mat_stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();

        // Format distribution
        let mut fmt_stmt = conn.prepare(
            "SELECT format, COUNT(*) FROM tracks GROUP BY format ORDER BY COUNT(*) DESC",
        )?;
        let format_distribution = fmt_stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();

        // Source distribution
        let mut src_stmt = conn.prepare(
            "SELECT source, COUNT(*) FROM tracks GROUP BY source ORDER BY COUNT(*) DESC",
        )?;
        let source_distribution = src_stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(LibraryStats {
            total_tracks,
            total_duration_ms,
            total_size_bytes,
            material_type_distribution,
            format_distribution,
            source_distribution,
            total_favorites,
            total_playlists,
            missing_files_count,
        })
    }

    // Phase 2.3.2-A: Album Grouping, Detail & Lazy Cover Queries
    pub fn get_albums_paged(
        &self,
        keyword: Option<String>,
        sort_by: Option<String>,
        sort_asc: Option<bool>,
        offset: usize,
        limit: usize,
    ) -> Result<PagedResult<AlbumSummary>> {
        let conn = self.lock_conn()?;
        library_queries::get_albums_paged(&conn, keyword, sort_by, sort_asc, offset, limit)
    }

    pub fn get_album_detail(&self, album_id: &str) -> Result<Option<AlbumDetail>> {
        let conn = self.lock_conn()?;
        library_queries::get_album_detail(&conn, album_id)
    }

    pub fn get_track_cover(&self, track_id: &str) -> Result<Option<String>> {
        let conn = self.lock_conn()?;
        library_queries::get_track_cover(&conn, track_id)
    }

    pub fn get_track_covers_batch(
        &self,
        track_ids: &[String],
    ) -> Result<std::collections::HashMap<String, Option<String>>> {
        let conn = self.lock_conn()?;
        library_queries::get_track_covers_batch(&conn, track_ids)
    }

    /// Explicitly invalidates the in-process library aggregation cache and bumps `cache_epoch`.
    /// Safe to invoke whether or not the caller currently holds `self.conn` (strictly locks only
    /// `artist_cache` after `cache_epoch` increment).
    pub fn invalidate_library_cache(&self) {
        self.cache_epoch.fetch_add(1, Ordering::SeqCst);
        let mut cache_guard = self.artist_cache.write().unwrap();
        *cache_guard = None;
    }

    // Phase 2.3.2-B: Artist Grouping, Detail & Separate Paging Queries
    pub fn get_artists_paged(
        &self,
        keyword: Option<String>,
        sort_by: Option<String>,
        sort_asc: Option<bool>,
        offset: usize,
        limit: usize,
    ) -> Result<PagedResult<ArtistSummary>> {
        artist_queries::get_artists_paged(self, keyword, sort_by, sort_asc, offset, limit)
    }

    pub fn get_artist_detail(&self, artist_id: &str) -> Result<Option<ArtistDetail>> {
        artist_queries::get_artist_detail(self, artist_id)
    }

    pub fn get_artist_tracks_paged(
        &self,
        artist_id: &str,
        sort_by: Option<String>,
        sort_asc: Option<bool>,
        offset: usize,
        limit: usize,
    ) -> Result<Option<PagedResult<ArtistTrackItem>>> {
        artist_queries::get_artist_tracks_paged(self, artist_id, sort_by, sort_asc, offset, limit)
    }

    pub fn get_artist_albums_paged(
        &self,
        artist_id: &str,
        sort_by: Option<String>,
        sort_asc: Option<bool>,
        offset: usize,
        limit: usize,
    ) -> Result<Option<PagedResult<ArtistAlbumParticipation>>> {
        artist_queries::get_artist_albums_paged(self, artist_id, sort_by, sort_asc, offset, limit)
    }
}

use rusqlite::{Connection, OptionalExtension, Result, Transaction, TransactionBehavior};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::db::Database;
use crate::db::library_queries::{
    AlbumCanonicalKey, LightTrackProjection, ResolvedAlbumGroup, build_album_groups_with_hasher,
    load_light_track_projections, sha256_digest,
};
use crate::models::{
    ArtistAlbumParticipation, ArtistAlbumRole, ArtistDetail, ArtistSummary, ArtistTrackItem,
    PagedResult,
};

pub const UNKNOWN_ARTIST_ID: &str = "art_unknown_artist";
pub const UNKNOWN_ARTIST_DISPLAY_NAME: &str = "Unknown Artist";
pub const DEFAULT_ARTIST_PAGE_LIMIT: usize = 50;
pub const MAX_ARTIST_PAGE_LIMIT: usize = 200;
pub const DEFAULT_ARTIST_TRACK_PAGE_LIMIT: usize = 50;
pub const MAX_ARTIST_TRACK_PAGE_LIMIT: usize = 200;
pub const DEFAULT_ARTIST_ALBUM_PAGE_LIMIT: usize = 50;
pub const MAX_ARTIST_ALBUM_PAGE_LIMIT: usize = 200;
pub const MAX_SNAPSHOT_REBUILD_RETRIES: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArtistCanonicalKey {
    UnknownArtist,
    Named { norm_artist: String },
}

fn write_len_prefixed_frame(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
    buf.extend_from_slice(bytes);
}

impl ArtistCanonicalKey {
    /// Serializes the canonical artist identity with 8-byte Big-Endian length-prefixed framing
    /// and strictly disjoint domain tags.
    pub fn encode_canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        match self {
            ArtistCanonicalKey::UnknownArtist => {
                write_len_prefixed_frame(&mut buf, "msm:artist:v1:unknown");
            }
            ArtistCanonicalKey::Named { norm_artist } => {
                write_len_prefixed_frame(&mut buf, "msm:artist:v1:named");
                write_len_prefixed_frame(&mut buf, norm_artist);
            }
        }
        buf
    }
}

/// Normalizes a raw `artist` string using Unicode whitespace trimming and Unicode lowercase folding,
/// strictly preserving full-string collaboration markers (`feat.`, commas, slashes, `&`).
pub fn normalize_artist_key(raw: Option<&str>) -> ArtistCanonicalKey {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => ArtistCanonicalKey::UnknownArtist,
        Some(trimmed) => ArtistCanonicalKey::Named {
            norm_artist: trimmed.to_lowercase(),
        },
    }
}

/// Generates a collection-independent, strictly injective Artist ID:
/// - `UnknownArtist` -> fixed `"art_unknown_artist"`
/// - `Named` -> `"art_<64-hex-SHA256>_<lossless-canonical-bytes-hex>"`
pub fn artist_id_with_hasher<H>(key: &ArtistCanonicalKey, hash_fn: H) -> String
where
    H: Fn(&[u8]) -> [u8; 32],
{
    match key {
        ArtistCanonicalKey::UnknownArtist => UNKNOWN_ARTIST_ID.to_string(),
        ArtistCanonicalKey::Named { .. } => {
            let canonical_bytes = key.encode_canonical_bytes();
            let digest = hash_fn(&canonical_bytes);
            format!(
                "art_{}_{}",
                hex::encode(digest),
                hex::encode(&canonical_bytes)
            )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotVersion {
    pub cache_epoch: u64,
    pub total_changes: i64,
    pub data_version: i64,
}

#[derive(Debug, Clone)]
pub struct ResolvedArtistGroup {
    pub canonical_key: ArtistCanonicalKey,
    pub summary: ArtistSummary,
    /// Indices into `ArtistLibrarySnapshot::projections` sorted in default album track order.
    pub primary_track_indices: Vec<usize>,
    /// Deduplicated non-Virtual-Singles participated albums keyed by Phase 2.3.2-A `album_id`.
    pub participated_albums: Vec<ArtistAlbumParticipation>,
}

#[derive(Debug)]
pub struct ArtistLibrarySnapshot {
    pub version: SnapshotVersion,
    pub projections: Vec<LightTrackProjection>,
    pub artists: Vec<ResolvedArtistGroup>,
    pub artist_index_by_id: HashMap<String, usize>,
}

fn pick_majority_display<'a, I>(raw_values: I) -> Option<String>
where
    I: Iterator<Item = &'a str>,
{
    let mut counts: HashMap<&'a str, usize> = HashMap::new();
    for val in raw_values {
        *counts.entry(val).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .max_by(|(val_a, cnt_a), (val_b, cnt_b)| cnt_a.cmp(cnt_b).then_with(|| val_b.cmp(val_a)))
        .map(|(val, _)| val.to_string())
}

fn intra_album_track_sort_key(
    t: &LightTrackProjection,
) -> (u32, u8, u32, String, String, String, String, String) {
    (
        t.disc_number.unwrap_or(1),
        if t.track_number.is_none() { 1 } else { 0 },
        t.track_number.unwrap_or(0),
        t.file_path.to_lowercase(),
        t.file_path.clone(),
        t.title.to_lowercase(),
        t.title.clone(),
        t.id.clone(),
    )
}

fn default_artist_track_order_key(
    t: &LightTrackProjection,
) -> (
    u8,
    String,
    String,
    (u32, u8, u32, String, String, String, String, String),
) {
    let album_trimmed = t.album.as_deref().map(str::trim).unwrap_or("");
    let album_missing = if album_trimmed.is_empty() { 1 } else { 0 };
    (
        album_missing,
        album_trimmed.to_lowercase(),
        album_trimmed.to_string(),
        intra_album_track_sort_key(t),
    )
}

fn album_participation_sort_key(
    p: &ArtistAlbumParticipation,
) -> (u8, u8, i64, String, String, String) {
    let role_rank = match p.role {
        ArtistAlbumRole::Both => 0,
        ArtistAlbumRole::AlbumArtist => 1,
        ArtistAlbumRole::TrackContributor => 2,
    };
    let (year_missing, neg_year) = match p.album.release_year {
        Some(y) => (0, -(y as i64)),
        None => (1, 0),
    };
    (
        role_rank,
        year_missing,
        neg_year,
        p.album.title.to_lowercase(),
        p.album.title.clone(),
        p.album.album_id.clone(),
    )
}

/// Pure grouping builder for artists, primary tracks, and participated albums (reusing Phase 2.3.2-A
/// formal album groups without modifying any database or audio file).
pub fn build_artist_groups_with_hasher<H>(
    projections: &[LightTrackProjection],
    album_groups: &[ResolvedAlbumGroup],
    hash_fn: H,
) -> Vec<ResolvedArtistGroup>
where
    H: Fn(&[u8]) -> [u8; 32],
{
    struct ArtistAccumulator {
        canonical_key: ArtistCanonicalKey,
        primary_indices: Vec<usize>,
    }

    let mut map: HashMap<ArtistCanonicalKey, ArtistAccumulator> = HashMap::new();
    let mut track_id_to_proj_idx: HashMap<&str, usize> = HashMap::with_capacity(projections.len());

    for (idx, proj) in projections.iter().enumerate() {
        track_id_to_proj_idx.insert(proj.id.as_str(), idx);
        let key = normalize_artist_key(proj.artist.as_deref());
        map.entry(key.clone())
            .or_insert_with(|| ArtistAccumulator {
                canonical_key: key,
                primary_indices: Vec::new(),
            })
            .primary_indices
            .push(idx);
    }

    // Build participated album relations keyed strictly by (norm_artist -> album_id) using formal A-stage groups
    struct AlbumContrib {
        album_group_idx: usize,
        is_album_artist: bool,
        matched_track_count: usize,
    }

    let mut album_contrib_by_artist: HashMap<String, HashMap<&str, AlbumContrib>> = HashMap::new();

    for (ag_idx, ag) in album_groups.iter().enumerate() {
        if ag.summary.is_virtual_singles {
            continue;
        }
        let album_id = ag.summary.album_id.as_str();

        // Ensure an entry exists even for pure AlbumArtist who has 0 TrackArtist tracks on this album
        if let AlbumCanonicalKey::Explicit { norm_aa, .. } = &ag.canonical_key {
            let named_key = ArtistCanonicalKey::Named {
                norm_artist: norm_aa.clone(),
            };
            map.entry(named_key.clone())
                .or_insert_with(|| ArtistAccumulator {
                    canonical_key: named_key,
                    primary_indices: Vec::new(),
                });

            let per_artist = album_contrib_by_artist.entry(norm_aa.clone()).or_default();
            let entry = per_artist.entry(album_id).or_insert(AlbumContrib {
                album_group_idx: ag_idx,
                is_album_artist: false,
                matched_track_count: 0,
            });
            entry.is_album_artist = true;
        }

        // Count TrackArtist contributions within this non-virtual album, deduplicated by album_id
        for track_id in &ag.track_ids {
            if let Some(&proj_idx) = track_id_to_proj_idx.get(track_id.as_str()) {
                if let ArtistCanonicalKey::Named { norm_artist } =
                    normalize_artist_key(projections[proj_idx].artist.as_deref())
                {
                    let per_artist = album_contrib_by_artist.entry(norm_artist).or_default();
                    let entry = per_artist.entry(album_id).or_insert(AlbumContrib {
                        album_group_idx: ag_idx,
                        is_album_artist: false,
                        matched_track_count: 0,
                    });
                    entry.matched_track_count += 1;
                }
            }
        }
    }

    let mut resolved = Vec::with_capacity(map.len());
    for (_, mut acc) in map {
        let is_unknown = matches!(acc.canonical_key, ArtistCanonicalKey::UnknownArtist);
        let artist_id = artist_id_with_hasher(&acc.canonical_key, &hash_fn);

        // Sort primary tracks strictly belonging to this artist's Track Artist
        acc.primary_indices.sort_by(|&ia, &ib| {
            default_artist_track_order_key(&projections[ia])
                .cmp(&default_artist_track_order_key(&projections[ib]))
        });

        let track_count = acc.primary_indices.len();
        let total_duration_ms: i64 = acc
            .primary_indices
            .iter()
            .map(|&i| projections[i].duration_ms.max(0))
            .sum();

        // Representative cover strictly from this artist's own Track Artist primary tracks
        let rep_track_id = acc
            .primary_indices
            .iter()
            .find(|&&i| projections[i].has_cover)
            .map(|&i| projections[i].id.clone());
        let has_cover = rep_track_id.is_some();

        let name = match &acc.canonical_key {
            ArtistCanonicalKey::UnknownArtist => UNKNOWN_ARTIST_DISPLAY_NAME.to_string(),
            ArtistCanonicalKey::Named { norm_artist } => pick_majority_display(
                acc.primary_indices
                    .iter()
                    .filter_map(|&i| projections[i].artist.as_deref().map(str::trim))
                    .filter(|s| !s.is_empty()),
            )
            .or_else(|| {
                // Pure AlbumArtist without any TrackArtist tracks: pick majority display of album_artist
                album_contrib_by_artist.get(norm_artist).and_then(|albums| {
                    pick_majority_display(
                        albums
                            .values()
                            .filter_map(|c| {
                                album_groups[c.album_group_idx]
                                    .summary
                                    .effective_album_artist
                                    .as_deref()
                            })
                            .map(str::trim)
                            .filter(|s| !s.is_empty()),
                    )
                })
            })
            .unwrap_or_else(|| norm_artist.clone()),
        };

        let mut participated_albums = match &acc.canonical_key {
            ArtistCanonicalKey::UnknownArtist => Vec::new(),
            ArtistCanonicalKey::Named { norm_artist } => album_contrib_by_artist
                .remove(norm_artist)
                .map(|albums| {
                    albums
                        .into_values()
                        .map(|c| {
                            let role = match (c.is_album_artist, c.matched_track_count > 0) {
                                (true, true) => ArtistAlbumRole::Both,
                                (true, false) => ArtistAlbumRole::AlbumArtist,
                                (false, true) => ArtistAlbumRole::TrackContributor,
                                (false, false) => unreachable!(),
                            };
                            ArtistAlbumParticipation {
                                album: album_groups[c.album_group_idx].summary.clone(),
                                role,
                                matched_track_count: c.matched_track_count,
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default(),
        };
        participated_albums
            .sort_by(|a, b| album_participation_sort_key(a).cmp(&album_participation_sort_key(b)));

        let album_count = participated_albums.len();

        resolved.push(ResolvedArtistGroup {
            canonical_key: acc.canonical_key,
            summary: ArtistSummary {
                artist_id,
                name,
                is_unknown_artist: is_unknown,
                track_count,
                album_count,
                total_duration_ms,
                has_cover,
                representative_track_id: rep_track_id,
            },
            primary_track_indices: acc.primary_indices,
            participated_albums,
        });
    }

    resolved
}

fn build_snapshot_from_projections(
    version: SnapshotVersion,
    projections: Vec<LightTrackProjection>,
) -> Arc<ArtistLibrarySnapshot> {
    let album_groups = build_album_groups_with_hasher(&projections, sha256_digest);
    let artists = build_artist_groups_with_hasher(&projections, &album_groups, sha256_digest);
    let mut artist_index_by_id = HashMap::with_capacity(artists.len());
    for (idx, group) in artists.iter().enumerate() {
        artist_index_by_id.insert(group.summary.artist_id.clone(), idx);
    }

    Arc::new(ArtistLibrarySnapshot {
        version,
        projections,
        artists,
        artist_index_by_id,
    })
}

/// Anchors the SQLite WAL read snapshot with a real table SELECT BEFORE inspecting
/// `cache_epoch`, `total_changes()`, and `PRAGMA data_version`, preventing DEFERRED transaction TOCTOU.
fn pin_and_read_snapshot_version(db: &Database, tx: &Transaction<'_>) -> Result<SnapshotVersion> {
    let _anchor: Option<i64> = tx
        .query_row("SELECT 1 FROM tracks LIMIT 1", [], |r| r.get(0))
        .optional()?;
    let cache_epoch = db.cache_epoch.load(Ordering::Acquire);
    let total_changes: i64 = tx.query_row("SELECT total_changes()", [], |r| r.get(0))?;
    let data_version: i64 = tx.pragma_query_value(None, "data_version", |r| r.get(0))?;
    Ok(SnapshotVersion {
        cache_epoch,
        total_changes,
        data_version,
    })
}

fn load_projections_in_tx(tx: &Transaction<'_>) -> Result<Vec<LightTrackProjection>> {
    load_light_track_projections(tx)
}

/// Core snapshot acquisition and consistent execution wrapper following:
/// Lock ordering: `artist_rebuild_mutex` -> `conn` -> `artist_cache` (short)
/// and ensuring CPU aggregation never runs while holding `conn` or `artist_cache` locks.
pub fn with_consistent_snapshot<F, T, H>(
    db: &Database,
    after_projection_hook: H,
    op: F,
) -> Result<T>
where
    F: Fn(&Transaction<'_>, &ArtistLibrarySnapshot) -> Result<T>,
    H: Fn(),
{
    // 1. Fast Hit Path: pin WAL read snapshot, check version, clone Arc, execute op in same tx
    {
        let mut conn = db.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Deferred)?;
        let v_now = pin_and_read_snapshot_version(db, &tx)?;

        let hit_snapshot = {
            let cache_guard = db.artist_cache.read().unwrap();
            cache_guard
                .as_ref()
                .filter(|snap| snap.version == v_now)
                .cloned()
        };

        if let Some(snapshot) = hit_snapshot {
            let result = op(&tx, &snapshot)?;
            drop(tx);
            return Ok(result);
        }
    }

    // 2. Cold / Miss Rebuild Path under Singleflight `artist_rebuild_mutex`
    let _rebuild_guard = db.artist_rebuild_mutex.lock().unwrap();

    for _attempt in 0..MAX_SNAPSHOT_REBUILD_RETRIES {
        // Step A: DCL check, then pin WAL read snapshot and load projections under `conn` lock
        let (v_before, projections) = {
            let mut conn = db.lock_conn()?;
            let tx = conn.transaction_with_behavior(TransactionBehavior::Deferred)?;
            let v_before = pin_and_read_snapshot_version(db, &tx)?;

            // Double-checked lock: another thread may have just published a valid snapshot
            let hit_snapshot = {
                let cache_guard = db.artist_cache.read().unwrap();
                cache_guard
                    .as_ref()
                    .filter(|snap| snap.version == v_before)
                    .cloned()
            };

            if let Some(snapshot) = hit_snapshot {
                let result = op(&tx, &snapshot)?;
                drop(tx);
                return Ok(result);
            }

            #[cfg(test)]
            db.artist_projection_scan_count
                .fetch_add(1, Ordering::SeqCst);

            let projections = load_projections_in_tx(&tx)?;
            drop(tx);
            (v_before, projections)
        };
        // `conn` lock is completely released here!

        // Test hook allowing unit tests to inject concurrent writes between projection and verification
        after_projection_hook();

        // Step B: Lock-free heavy CPU aggregation
        let candidate = build_snapshot_from_projections(v_before, projections);

        // Step C: Re-acquire `conn`, pin WAL snapshot, verify version, conditionally publish, and execute op
        let mut conn = db.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Deferred)?;
        let v_after = pin_and_read_snapshot_version(db, &tx)?;

        if v_after == v_before {
            {
                let mut cache_guard = db.artist_cache.write().unwrap();
                *cache_guard = Some(Arc::clone(&candidate));
            }
            let result = op(&tx, &candidate)?;
            drop(tx);
            return Ok(result);
        }
        // Concurrent mutation detected: discard stale candidate snapshot and retry
        drop(tx);
    }

    Err(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(1),
        Some("Concurrent library updates prevented consistent artist snapshot rebuild".to_string()),
    ))
}

fn fetch_artist_track_items_by_ids(
    conn: &Connection,
    track_ids: &[String],
) -> Result<Vec<ArtistTrackItem>> {
    let mut items = Vec::with_capacity(track_ids.len());
    for chunk in track_ids.chunks(500) {
        let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("?{}", i)).collect();
        let sql = format!(
            "SELECT t.id, t.title, t.artist, t.album, t.album_artist,
                    t.track_number, t.track_total, t.disc_number, t.disc_total,
                    t.release_year, t.release_date, t.duration_ms, t.file_path,
                    t.format, t.sample_rate, t.bit_depth, t.channels, t.bitrate,
                    t.status, t.rating,
                    (t.cover_path IS NOT NULL AND t.cover_path != '') AS has_cover,
                    CASE WHEN f.track_id IS NOT NULL THEN 1 ELSE 0 END AS is_fav
             FROM tracks t
             LEFT JOIN favorites f ON t.id = f.track_id
             WHERE t.id IN ({})",
            placeholders.join(",")
        );
        let mut stmt = conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> =
            chunk.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(param_refs.as_slice(), |r| {
            let has_cover_int: i64 = r.get(20)?;
            let is_fav_int: i64 = r.get(21)?;
            Ok(ArtistTrackItem {
                id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                album_artist: r.get(4)?,
                track_number: r.get(5)?,
                track_total: r.get(6)?,
                disc_number: r.get(7)?,
                disc_total: r.get(8)?,
                release_year: r.get(9)?,
                release_date: r.get(10)?,
                duration_ms: r.get(11)?,
                file_path: r.get(12)?,
                format: r.get(13)?,
                sample_rate: r.get(14)?,
                bit_depth: r.get(15)?,
                channels: r.get(16)?,
                bitrate: r.get(17)?,
                status: r.get(18)?,
                rating: r.get(19)?,
                has_cover: has_cover_int != 0,
                is_favorite: is_fav_int != 0,
            })
        })?;
        for row in rows {
            items.push(row?);
        }
    }

    // Preserve exact page slice ordering
    let pos_map: HashMap<&str, usize> = track_ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    items.sort_by_key(|t| pos_map.get(t.id.as_str()).copied().unwrap_or(usize::MAX));
    Ok(items)
}

pub fn get_artists_paged(
    db: &Database,
    keyword: Option<String>,
    sort_by: Option<String>,
    sort_asc: Option<bool>,
    offset: usize,
    limit: usize,
) -> Result<PagedResult<ArtistSummary>> {
    with_consistent_snapshot(
        db,
        || {},
        |_tx, snapshot| {
            let mut list: Vec<&ArtistSummary> =
                snapshot.artists.iter().map(|g| &g.summary).collect();

            if let Some(kw) = keyword.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                let kw_lower = kw.to_lowercase();
                list.retain(|s| s.name.to_lowercase().contains(&kw_lower));
            }

            let asc = sort_asc.unwrap_or_else(|| {
                !matches!(
                    sort_by.as_deref(),
                    Some("track_count") | Some("album_count") | Some("duration")
                )
            });

            list.sort_by(|a, b| {
                // Keep Unknown Artist pinned at the end of list
                let unk_cmp = a.is_unknown_artist.cmp(&b.is_unknown_artist);
                if unk_cmp != std::cmp::Ordering::Equal {
                    return unk_cmp;
                }

                let primary = match sort_by.as_deref() {
                    Some("track_count") => {
                        let c = a.track_count.cmp(&b.track_count);
                        if asc { c } else { c.reverse() }
                    }
                    Some("album_count") => {
                        let c = a.album_count.cmp(&b.album_count);
                        if asc { c } else { c.reverse() }
                    }
                    Some("duration") => {
                        let c = a.total_duration_ms.cmp(&b.total_duration_ms);
                        if asc { c } else { c.reverse() }
                    }
                    _ => {
                        let c = a.name.to_lowercase().cmp(&b.name.to_lowercase());
                        if asc { c } else { c.reverse() }
                    }
                };

                primary
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                    .then_with(|| a.name.cmp(&b.name))
                    .then_with(|| a.artist_id.cmp(&b.artist_id))
            });

            let effective_limit = limit.clamp(1, MAX_ARTIST_PAGE_LIMIT);
            let total = list.len();
            let start = offset.min(total);
            let end = start.saturating_add(effective_limit).min(total);
            let items = list[start..end].iter().map(|&s| s.clone()).collect();
            let has_more = end < total;

            Ok(PagedResult {
                items,
                total,
                offset: start,
                limit: effective_limit,
                has_more,
            })
        },
    )
}

pub fn get_artist_detail(db: &Database, artist_id: &str) -> Result<Option<ArtistDetail>> {
    with_consistent_snapshot(
        db,
        || {},
        |_tx, snapshot| {
            Ok(snapshot
                .artist_index_by_id
                .get(artist_id)
                .map(|&idx| ArtistDetail::from(&snapshot.artists[idx].summary)))
        },
    )
}

pub fn get_artist_tracks_paged(
    db: &Database,
    artist_id: &str,
    sort_by: Option<String>,
    sort_asc: Option<bool>,
    offset: usize,
    limit: usize,
) -> Result<Option<PagedResult<ArtistTrackItem>>> {
    with_consistent_snapshot(
        db,
        || {},
        |tx, snapshot| {
            let Some(&group_idx) = snapshot.artist_index_by_id.get(artist_id) else {
                return Ok(None);
            };
            let group = &snapshot.artists[group_idx];

            let asc = sort_asc.unwrap_or_else(|| {
                !matches!(
                    sort_by.as_deref(),
                    Some("duration") | Some("year") | Some("release_year")
                )
            });

            let mut sorted_indices = group.primary_track_indices.clone();
            match sort_by.as_deref() {
                Some("title") => {
                    sorted_indices.sort_by(|&ia, &ib| {
                        let ta = &snapshot.projections[ia];
                        let tb = &snapshot.projections[ib];
                        let c = ta
                            .title
                            .to_lowercase()
                            .cmp(&tb.title.to_lowercase())
                            .then_with(|| ta.title.cmp(&tb.title));
                        let directed = if asc { c } else { c.reverse() };
                        directed.then_with(|| ta.id.cmp(&tb.id))
                    });
                }
                Some("duration") => {
                    sorted_indices.sort_by(|&ia, &ib| {
                        let ta = &snapshot.projections[ia];
                        let tb = &snapshot.projections[ib];
                        let c = ta.duration_ms.cmp(&tb.duration_ms);
                        let directed = if asc { c } else { c.reverse() };
                        directed
                            .then_with(|| ta.title.to_lowercase().cmp(&tb.title.to_lowercase()))
                            .then_with(|| ta.id.cmp(&tb.id))
                    });
                }
                Some("year") | Some("release_year") => {
                    sorted_indices.sort_by(|&ia, &ib| {
                        let ta = &snapshot.projections[ia];
                        let tb = &snapshot.projections[ib];
                        let c = match (ta.release_year, tb.release_year) {
                            (Some(ya), Some(yb)) => {
                                if asc {
                                    ya.cmp(&yb)
                                } else {
                                    yb.cmp(&ya)
                                }
                            }
                            (Some(_), None) => std::cmp::Ordering::Less,
                            (None, Some(_)) => std::cmp::Ordering::Greater,
                            (None, None) => std::cmp::Ordering::Equal,
                        };
                        c.then_with(|| {
                            default_artist_track_order_key(ta)
                                .cmp(&default_artist_track_order_key(tb))
                        })
                    });
                }
                _ => {
                    // Default / "album": keep missing-album tracks strictly at end and keep
                    // intra-album tracks in ascending disc/track/path/title/id order even when desc.
                    if !asc {
                        sorted_indices.sort_by(|&ia, &ib| {
                            let ta = &snapshot.projections[ia];
                            let tb = &snapshot.projections[ib];
                            let alb_a = ta.album.as_deref().map(str::trim).unwrap_or("");
                            let alb_b = tb.album.as_deref().map(str::trim).unwrap_or("");
                            let miss_a = if alb_a.is_empty() { 1u8 } else { 0u8 };
                            let miss_b = if alb_b.is_empty() { 1u8 } else { 0u8 };

                            miss_a
                                .cmp(&miss_b)
                                .then_with(|| alb_b.to_lowercase().cmp(&alb_a.to_lowercase()))
                                .then_with(|| alb_b.cmp(alb_a))
                                .then_with(|| {
                                    intra_album_track_sort_key(ta)
                                        .cmp(&intra_album_track_sort_key(tb))
                                })
                        });
                    }
                }
            }

            let effective_limit = limit.clamp(1, MAX_ARTIST_TRACK_PAGE_LIMIT);
            let total = sorted_indices.len();
            let start = offset.min(total);
            let end = start.saturating_add(effective_limit).min(total);
            let page_track_ids: Vec<String> = sorted_indices[start..end]
                .iter()
                .map(|&i| snapshot.projections[i].id.clone())
                .collect();

            let items = if page_track_ids.is_empty() {
                Vec::new()
            } else {
                fetch_artist_track_items_by_ids(tx, &page_track_ids)?
            };

            Ok(Some(PagedResult {
                items,
                total,
                offset: start,
                limit: effective_limit,
                has_more: end < total,
            }))
        },
    )
}

pub fn get_artist_albums_paged(
    db: &Database,
    artist_id: &str,
    sort_by: Option<String>,
    sort_asc: Option<bool>,
    offset: usize,
    limit: usize,
) -> Result<Option<PagedResult<ArtistAlbumParticipation>>> {
    with_consistent_snapshot(
        db,
        || {},
        |_tx, snapshot| {
            let Some(&group_idx) = snapshot.artist_index_by_id.get(artist_id) else {
                return Ok(None);
            };
            let group = &snapshot.artists[group_idx];

            let asc = sort_asc.unwrap_or_else(|| {
                !matches!(
                    sort_by.as_deref(),
                    Some("year") | Some("release_year") | Some("track_count") | None
                )
            });

            let mut list = group.participated_albums.clone();
            list.sort_by(|a, b| {
                let primary = match sort_by.as_deref() {
                    Some("title") => {
                        let c = a
                            .album
                            .title
                            .to_lowercase()
                            .cmp(&b.album.title.to_lowercase())
                            .then_with(|| a.album.title.cmp(&b.album.title));
                        if asc { c } else { c.reverse() }
                    }
                    Some("track_count") => {
                        let c = a.album.track_count.cmp(&b.album.track_count);
                        if asc { c } else { c.reverse() }
                    }
                    Some("role") => {
                        let rank = |r: ArtistAlbumRole| match r {
                            ArtistAlbumRole::Both => 0u8,
                            ArtistAlbumRole::AlbumArtist => 1,
                            ArtistAlbumRole::TrackContributor => 2,
                        };
                        let c = rank(a.role).cmp(&rank(b.role));
                        if asc { c } else { c.reverse() }
                    }
                    _ => {
                        // Default: year descending (missing years always placed after known years)
                        match (a.album.release_year, b.album.release_year) {
                            (Some(ya), Some(yb)) => {
                                if asc {
                                    ya.cmp(&yb)
                                } else {
                                    yb.cmp(&ya)
                                }
                            }
                            (Some(_), None) => std::cmp::Ordering::Less,
                            (None, Some(_)) => std::cmp::Ordering::Greater,
                            (None, None) => std::cmp::Ordering::Equal,
                        }
                    }
                };

                primary
                    .then_with(|| {
                        a.album
                            .title
                            .to_lowercase()
                            .cmp(&b.album.title.to_lowercase())
                    })
                    .then_with(|| a.album.album_id.cmp(&b.album.album_id))
            });

            let effective_limit = limit.clamp(1, MAX_ARTIST_ALBUM_PAGE_LIMIT);
            let total = list.len();
            let start = offset.min(total);
            let end = start.saturating_add(effective_limit).min(total);
            let items = list[start..end].to_vec();

            Ok(Some(PagedResult {
                items,
                total,
                offset: start,
                limit: effective_limit,
                has_more: end < total,
            }))
        },
    )
}

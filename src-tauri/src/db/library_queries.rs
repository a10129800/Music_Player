use rusqlite::{Connection, Result, params};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::models::{
    AlbumDetail, AlbumSummary, AlbumTrackItem, AlbumUncertaintyReason, EffectiveAlbumArtistSource,
    PagedResult,
};

pub const VIRTUAL_SINGLES_ALBUM_ID: &str = "alb_virtual_singles";
pub const VARIOUS_ARTISTS_INFERRED_LABEL: &str = "Various Artists（推定）";
pub const DEFAULT_ALBUM_PAGE_LIMIT: usize = 50;
pub const MAX_ALBUM_PAGE_LIMIT: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlbumCanonicalKey {
    VirtualSingles,
    Explicit {
        norm_album: String,
        norm_aa: String,
    },
    Uncertain {
        norm_album: String,
        album_root_dir: String,
    },
}

fn write_len_prefixed_frame(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
    buf.extend_from_slice(bytes);
}

impl AlbumCanonicalKey {
    /// Serializes the canonical album identity with 8-byte Big-Endian length-prefixed framing
    /// and strictly disjoint domain tags for explicit vs uncertain groups.
    pub fn encode_canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        match self {
            AlbumCanonicalKey::VirtualSingles => {
                write_len_prefixed_frame(&mut buf, "msm:album:v1:virt");
            }
            AlbumCanonicalKey::Explicit {
                norm_album,
                norm_aa,
            } => {
                write_len_prefixed_frame(&mut buf, "msm:album:v1:expl");
                write_len_prefixed_frame(&mut buf, norm_album);
                write_len_prefixed_frame(&mut buf, norm_aa);
            }
            AlbumCanonicalKey::Uncertain {
                norm_album,
                album_root_dir,
            } => {
                write_len_prefixed_frame(&mut buf, "msm:album:v1:unct");
                write_len_prefixed_frame(&mut buf, norm_album);
                write_len_prefixed_frame(&mut buf, album_root_dir);
            }
        }
        buf
    }
}

pub fn sha256_digest(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

pub fn is_disc_subfolder(folder_name: &str) -> bool {
    let lower = folder_name.trim().to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("disc") {
        r
    } else if let Some(r) = lower.strip_prefix("disk") {
        r
    } else if let Some(r) = lower.strip_prefix("cd") {
        r
    } else {
        return false;
    };

    let digits = rest.trim_start_matches(|c: char| c == ' ' || c == '-' || c == '_');
    !digits.is_empty() && digits.len() <= 3 && digits.bytes().all(|b| b.is_ascii_digit())
}

pub fn normalize_album_root_dir(file_path: &str) -> String {
    let Some(mut dir_path) = Path::new(file_path).parent() else {
        return String::new();
    };

    if let Some(last_name) = dir_path.file_name().and_then(|n| n.to_str()) {
        if is_disc_subfolder(last_name) {
            if let Some(parent_dir) = dir_path.parent() {
                if !parent_dir.as_os_str().is_empty() {
                    dir_path = parent_dir;
                }
            }
        }
    }

    let mut normalized = dir_path.to_string_lossy().replace('/', "\\");
    // Preserve Windows drive root like "d:\" while stripping trailing backslashes from normal folders
    while normalized.len() > 3 && normalized.ends_with('\\') {
        normalized.pop();
    }
    normalized.to_lowercase()
}

#[derive(Debug, Clone)]
pub struct LightTrackProjection {
    pub id: String,
    pub title: String,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub artist: Option<String>,
    pub file_path: String,
    pub duration_ms: i64,
    pub disc_number: Option<u32>,
    pub track_number: Option<u32>,
    pub release_year: Option<u32>,
    pub release_date: Option<String>,
    pub has_cover: bool,
}

#[derive(Debug, Clone)]
pub struct ResolvedAlbumGroup {
    pub canonical_key: AlbumCanonicalKey,
    pub summary: AlbumSummary,
    pub track_ids: Vec<String>,
}

struct CandidateAccumulator<'a> {
    canonical_key: AlbumCanonicalKey,
    is_virtual_singles: bool,
    tracks: Vec<&'a LightTrackProjection>,
    album_root_dirs: HashSet<String>,
}

impl<'a> CandidateAccumulator<'a> {
    fn new(canonical_key: AlbumCanonicalKey, is_virtual_singles: bool) -> Self {
        Self {
            canonical_key,
            is_virtual_singles,
            tracks: Vec::new(),
            album_root_dirs: HashSet::new(),
        }
    }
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

fn make_track_sort_key(
    disc_number: Option<u32>,
    track_number: Option<u32>,
    file_path: &str,
    title: &str,
    id: &str,
) -> (u32, u8, u32, String, String, String, String, String) {
    (
        disc_number.unwrap_or(1),
        if track_number.is_none() { 1 } else { 0 },
        track_number.unwrap_or(0),
        file_path.to_lowercase(),
        file_path.to_string(),
        title.to_lowercase(),
        title.to_string(),
        id.to_string(),
    )
}

fn track_order_key(
    t: &LightTrackProjection,
) -> (u32, u8, u32, String, String, String, String, String) {
    make_track_sort_key(t.disc_number, t.track_number, &t.file_path, &t.title, &t.id)
}

fn album_track_item_order_key(
    t: &AlbumTrackItem,
) -> (u32, u8, u32, String, String, String, String, String) {
    make_track_sort_key(t.disc_number, t.track_number, &t.file_path, &t.title, &t.id)
}

fn resolve_effective_album_artist(
    canonical_key: &AlbumCanonicalKey,
    tracks: &[&LightTrackProjection],
) -> (Option<String>, EffectiveAlbumArtistSource, bool) {
    if matches!(canonical_key, AlbumCanonicalKey::VirtualSingles) {
        return (None, EffectiveAlbumArtistSource::Unknown, false);
    }

    if matches!(canonical_key, AlbumCanonicalKey::Explicit { .. }) {
        let display = pick_majority_display(
            tracks
                .iter()
                .filter_map(|t| t.album_artist.as_deref().map(str::trim))
                .filter(|s| !s.is_empty()),
        );
        return (
            display,
            EffectiveAlbumArtistSource::ExplicitAlbumArtist,
            false,
        );
    }

    // Uncertain: infer strictly within the finalized candidate group
    let mut norm_artist_displays: HashMap<String, Vec<&str>> = HashMap::new();
    for t in tracks {
        if let Some(trimmed) = t.artist.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            norm_artist_displays
                .entry(trimmed.to_lowercase())
                .or_default()
                .push(trimmed);
        }
    }

    match norm_artist_displays.len() {
        0 => (None, EffectiveAlbumArtistSource::Unknown, false),
        1 => {
            let values = norm_artist_displays
                .into_values()
                .next()
                .unwrap_or_default();
            let display = pick_majority_display(values.into_iter());
            (display, EffectiveAlbumArtistSource::TrackArtistUnique, true)
        }
        _ => (
            Some(VARIOUS_ARTISTS_INFERRED_LABEL.to_string()),
            EffectiveAlbumArtistSource::VariousArtistsInferred,
            true,
        ),
    }
}

pub fn build_album_groups_with_hasher<H>(
    projections: &[LightTrackProjection],
    hash_fn: H,
) -> Vec<ResolvedAlbumGroup>
where
    H: Fn(&[u8]) -> [u8; 32],
{
    let mut groups_map: HashMap<AlbumCanonicalKey, CandidateAccumulator<'_>> = HashMap::new();
    // Collect explicit album_artist values seen per (norm_album, album_root_dir) solely for non-binding hints
    let mut folder_explicit_aas: HashMap<(String, String), HashSet<String>> = HashMap::new();

    for track in projections {
        let trimmed_album = track.album.as_deref().map(str::trim).unwrap_or("");
        if trimmed_album.is_empty() {
            let key = AlbumCanonicalKey::VirtualSingles;
            let entry = groups_map
                .entry(key.clone())
                .or_insert_with(|| CandidateAccumulator::new(key, true));
            entry.tracks.push(track);
            continue;
        }

        let norm_album = trimmed_album.to_lowercase();
        let album_root_dir = normalize_album_root_dir(&track.file_path);

        if let Some(trimmed_aa) = track
            .album_artist
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            folder_explicit_aas
                .entry((norm_album.clone(), album_root_dir.clone()))
                .or_default()
                .insert(trimmed_aa.to_string());

            let key = AlbumCanonicalKey::Explicit {
                norm_album,
                norm_aa: trimmed_aa.to_lowercase(),
            };
            let entry = groups_map
                .entry(key.clone())
                .or_insert_with(|| CandidateAccumulator::new(key, false));
            entry.album_root_dirs.insert(album_root_dir);
            entry.tracks.push(track);
        } else {
            // Missing album_artist: strictly keep as an independent uncertain candidate group
            let key = AlbumCanonicalKey::Uncertain {
                norm_album,
                album_root_dir: album_root_dir.clone(),
            };
            let entry = groups_map
                .entry(key.clone())
                .or_insert_with(|| CandidateAccumulator::new(key, false));
            entry.album_root_dirs.insert(album_root_dir);
            entry.tracks.push(track);
        }
    }

    // Assign collision-safe Album IDs without ever merging distinct canonical keys
    struct GroupWithHash<'a> {
        acc: CandidateAccumulator<'a>,
        canonical_bytes: Vec<u8>,
        id_128: String,
        id_256: String,
    }

    let mut hashed_groups: Vec<GroupWithHash<'_>> = Vec::with_capacity(groups_map.len());
    let mut count_128: HashMap<String, usize> = HashMap::new();

    for (_, acc) in groups_map {
        if acc.canonical_key == AlbumCanonicalKey::VirtualSingles {
            hashed_groups.push(GroupWithHash {
                acc,
                canonical_bytes: Vec::new(),
                id_128: VIRTUAL_SINGLES_ALBUM_ID.to_string(),
                id_256: VIRTUAL_SINGLES_ALBUM_ID.to_string(),
            });
            continue;
        }

        let canonical_bytes = acc.canonical_key.encode_canonical_bytes();
        let digest = hash_fn(&canonical_bytes);
        let id_128 = format!("alb_{}", hex::encode(&digest[..16]));
        let id_256 = format!("alb_{}", hex::encode(digest));
        *count_128.entry(id_128.clone()).or_insert(0) += 1;

        hashed_groups.push(GroupWithHash {
            acc,
            canonical_bytes,
            id_128,
            id_256,
        });
    }

    let mut count_256: HashMap<String, usize> = HashMap::new();
    for g in &hashed_groups {
        if g.acc.canonical_key != AlbumCanonicalKey::VirtualSingles
            && count_128.get(&g.id_128).copied().unwrap_or(0) > 1
        {
            *count_256.entry(g.id_256.clone()).or_insert(0) += 1;
        }
    }

    let mut resolved = Vec::with_capacity(hashed_groups.len());
    for g in hashed_groups {
        let album_id = if g.acc.canonical_key == AlbumCanonicalKey::VirtualSingles {
            VIRTUAL_SINGLES_ALBUM_ID.to_string()
        } else if count_128.get(&g.id_128).copied().unwrap_or(0) == 1 {
            g.id_128
        } else {
            eprintln!(
                "Warning: 128-bit Album ID collision detected for key {:?}; escalating to 256-bit",
                g.acc.canonical_key
            );
            if count_256.get(&g.id_256).copied().unwrap_or(0) == 1 {
                g.id_256
            } else {
                // Final deterministic disambiguation using the injective canonical bytes directly
                // (independent of other groups or sort position).
                format!("{}_{}", g.id_256, hex::encode(&g.canonical_bytes))
            }
        };

        let title = if g.acc.is_virtual_singles {
            "Singles".to_string()
        } else {
            pick_majority_display(
                g.acc
                    .tracks
                    .iter()
                    .filter_map(|t| t.album.as_deref().map(str::trim))
                    .filter(|s| !s.is_empty()),
            )
            .unwrap_or_else(|| "Untitled Album".to_string())
        };

        let (effective_album_artist, effective_source, is_inferred) =
            resolve_effective_album_artist(&g.acc.canonical_key, &g.acc.tracks);

        let (is_uncertain, uncertainty_reason, suggested_hint) = match &g.acc.canonical_key {
            AlbumCanonicalKey::Uncertain {
                norm_album,
                album_root_dir,
            } => {
                let hint = folder_explicit_aas
                    .get(&(norm_album.clone(), album_root_dir.clone()))
                    .and_then(|set| {
                        let norm_set: HashSet<String> =
                            set.iter().map(|s| s.to_lowercase()).collect();
                        if norm_set.len() == 1 {
                            set.iter().next().cloned()
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        if effective_source == EffectiveAlbumArtistSource::TrackArtistUnique {
                            effective_album_artist.clone()
                        } else {
                            None
                        }
                    });
                (true, Some(AlbumUncertaintyReason::MissingAlbumArtist), hint)
            }
            _ => (false, None, None),
        };

        let track_count = g.acc.tracks.len();
        let total_duration_ms: i64 = g.acc.tracks.iter().map(|t| t.duration_ms.max(0)).sum();

        let disc_count = g
            .acc
            .tracks
            .iter()
            .map(|t| t.disc_number.unwrap_or(1))
            .collect::<HashSet<u32>>()
            .len()
            .max(1);

        let release_year = g.acc.tracks.iter().filter_map(|t| t.release_year).max();
        let release_date = g
            .acc
            .tracks
            .iter()
            .filter_map(|t| t.release_date.as_deref())
            .max_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)))
            .map(|s| s.to_string());

        let rep_track = g
            .acc
            .tracks
            .iter()
            .filter(|t| t.has_cover)
            .min_by(|a, b| track_order_key(a).cmp(&track_order_key(b)));

        let has_cover = rep_track.is_some();
        let representative_track_id = rep_track.map(|t| t.id.clone());

        let mut sorted_tracks = g.acc.tracks;
        sorted_tracks.sort_by(|a, b| track_order_key(a).cmp(&track_order_key(b)));
        let track_ids = sorted_tracks.into_iter().map(|t| t.id.clone()).collect();

        resolved.push(ResolvedAlbumGroup {
            canonical_key: g.acc.canonical_key,
            summary: AlbumSummary {
                album_id,
                title,
                is_virtual_singles: g.acc.is_virtual_singles,
                effective_album_artist,
                effective_album_artist_source: effective_source,
                is_album_artist_inferred: is_inferred,
                is_uncertain,
                uncertainty_reason,
                suggested_album_artist_hint: suggested_hint,
                track_count,
                total_duration_ms,
                release_year,
                release_date,
                disc_count,
                has_cover,
                representative_track_id,
            },
            track_ids,
        });
    }

    resolved
}

pub fn load_light_track_projections(conn: &Connection) -> Result<Vec<LightTrackProjection>> {
    let mut stmt = conn.prepare(
        "SELECT id, title, album, album_artist, artist, file_path, duration_ms,
                disc_number, track_number, release_year, release_date,
                (cover_path IS NOT NULL AND cover_path != '') AS has_cover
         FROM tracks",
    )?;
    let rows = stmt.query_map([], |r| {
        let has_cover_int: i64 = r.get(11)?;
        Ok(LightTrackProjection {
            id: r.get(0)?,
            title: r.get(1)?,
            album: r.get(2)?,
            album_artist: r.get(3)?,
            artist: r.get(4)?,
            file_path: r.get(5)?,
            duration_ms: r.get(6)?,
            disc_number: r.get(7)?,
            track_number: r.get(8)?,
            release_year: r.get(9)?,
            release_date: r.get(10)?,
            has_cover: has_cover_int != 0,
        })
    })?;

    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn get_albums_paged(
    conn: &Connection,
    keyword: Option<String>,
    sort_by: Option<String>,
    sort_asc: Option<bool>,
    offset: usize,
    limit: usize,
) -> Result<PagedResult<AlbumSummary>> {
    let projections = load_light_track_projections(conn)?;
    let mut groups = build_album_groups_with_hasher(&projections, sha256_digest);

    if let Some(kw) = keyword.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let kw_lower = kw.to_lowercase();
        groups.retain(|g| {
            g.summary.title.to_lowercase().contains(&kw_lower)
                || g.summary
                    .effective_album_artist
                    .as_deref()
                    .map(|a| a.to_lowercase().contains(&kw_lower))
                    .unwrap_or(false)
        });
    }

    let asc = sort_asc.unwrap_or_else(|| {
        !matches!(
            sort_by.as_deref(),
            Some("year") | Some("release_year") | Some("track_count") | Some("duration")
        )
    });

    groups.sort_by(|a, b| {
        let sa = &a.summary;
        let sb = &b.summary;

        // Keep Virtual Singles deterministically pinned at the end
        let virt_cmp = sa.is_virtual_singles.cmp(&sb.is_virtual_singles);
        if virt_cmp != std::cmp::Ordering::Equal {
            return virt_cmp;
        }

        let primary = match sort_by.as_deref() {
            Some("artist") => {
                let aa = sa
                    .effective_album_artist
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase();
                let ab = sb
                    .effective_album_artist
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase();
                let cmp = sa
                    .effective_album_artist
                    .is_none()
                    .cmp(&sb.effective_album_artist.is_none())
                    .then_with(|| aa.cmp(&ab));
                if asc { cmp } else { cmp.reverse() }
            }
            Some("year") | Some("release_year") => {
                let cmp = match (sa.release_year, sb.release_year) {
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
                cmp
            }
            Some("track_count") => {
                let cmp = sa.track_count.cmp(&sb.track_count);
                if asc { cmp } else { cmp.reverse() }
            }
            Some("duration") => {
                let cmp = sa.total_duration_ms.cmp(&sb.total_duration_ms);
                if asc { cmp } else { cmp.reverse() }
            }
            _ => {
                let cmp = sa.title.to_lowercase().cmp(&sb.title.to_lowercase());
                if asc { cmp } else { cmp.reverse() }
            }
        };

        primary
            .then_with(|| sa.title.to_lowercase().cmp(&sb.title.to_lowercase()))
            .then_with(|| sa.title.cmp(&sb.title))
            .then_with(|| sa.album_id.cmp(&sb.album_id))
    });

    let effective_limit = limit.min(MAX_ALBUM_PAGE_LIMIT);
    let total = groups.len();
    let start = offset.min(total);
    let end = start.saturating_add(effective_limit).min(total);
    let items: Vec<AlbumSummary> = groups[start..end]
        .iter()
        .map(|g| g.summary.clone())
        .collect();
    let has_more = end < total;

    Ok(PagedResult {
        items,
        total,
        offset: start,
        limit: effective_limit,
        has_more,
    })
}

pub fn get_album_detail(conn: &Connection, album_id: &str) -> Result<Option<AlbumDetail>> {
    let projections = load_light_track_projections(conn)?;
    let groups = build_album_groups_with_hasher(&projections, sha256_digest);

    let Some(target) = groups.into_iter().find(|g| g.summary.album_id == album_id) else {
        return Ok(None);
    };

    let mut tracks = Vec::with_capacity(target.track_ids.len());
    for chunk in target.track_ids.chunks(500) {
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
            Ok(AlbumTrackItem {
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
            tracks.push(row?);
        }
    }

    tracks.sort_by(|a, b| album_track_item_order_key(a).cmp(&album_track_item_order_key(b)));

    Ok(Some(AlbumDetail {
        summary: target.summary,
        tracks,
    }))
}

pub fn get_track_cover(conn: &Connection, track_id: &str) -> Result<Option<String>> {
    let mut stmt = conn.prepare("SELECT cover_path FROM tracks WHERE id = ?1")?;
    let mut rows = stmt.query(params![track_id])?;
    if let Some(row) = rows.next()? {
        let cover: Option<String> = row.get(0)?;
        Ok(cover.filter(|s| !s.is_empty()))
    } else {
        Ok(None)
    }
}

pub fn get_track_covers_batch(
    conn: &Connection,
    track_ids: &[String],
) -> Result<HashMap<String, Option<String>>> {
    let mut map = HashMap::new();
    if track_ids.is_empty() {
        return Ok(map);
    }

    for chunk in track_ids.chunks(500) {
        let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("?{}", i)).collect();
        let sql = format!(
            "SELECT id, cover_path FROM tracks WHERE id IN ({})",
            placeholders.join(",")
        );
        let mut stmt = conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> =
            chunk.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(param_refs.as_slice(), |r| {
            let id: String = r.get(0)?;
            let cover: Option<String> = r.get(1)?;
            Ok((id, cover.filter(|s| !s.is_empty())))
        })?;
        for row in rows {
            let (id, cover) = row?;
            map.insert(id, cover);
        }
    }

    Ok(map)
}

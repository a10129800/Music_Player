use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub track_total: Option<u32>,
    pub disc_number: Option<u32>,
    pub disc_total: Option<u32>,
    pub release_year: Option<u32>,
    pub release_date: Option<String>,
    pub duration_ms: i64,
    pub file_path: String,
    pub file_size: i64,
    pub file_modified_time_ms: Option<i64>,
    pub metadata_scanned_at: Option<String>,
    pub sha256: String,
    pub format: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub channels: Option<u16>,
    pub bitrate: Option<u32>,
    pub material_type: String, // 一般歌曲, 背景音樂 BGM, 音效 SFX, 環境音, 影片配樂, 遊戲音樂, 演奏／純音樂
    pub source: String,        // 個人收藏, 網路下載, AI 生成, 遊戲音樂, 自行錄製, 自訂
    pub license_type: String,  // Personal Use, Commercial, CC-BY, Royalty-Free, etc.
    pub license_url: Option<String>,
    pub license_proof: Option<String>,
    pub ai_tool: Option<String>, // Suno, Udio, etc.
    pub ai_prompt: Option<String>,
    pub ai_date: Option<String>,
    pub rating: i32, // 0 to 5
    pub notes: Option<String>,
    pub status: String, // normal, missing, unreadable, pending_relocation
    pub primary_version_id: Option<String>,
    pub waveform_data: Option<String>, // JSON array of numbers
    pub cover_path: Option<String>,
    pub lyrics: Option<String>,
    pub play_count: i64,
    pub last_played_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub tags: Vec<Tag>,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub category: String, // Emotion, Scene, Genre, Custom
    pub color: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub is_smart: bool,
    pub rules_json: Option<String>,
    pub cover_path: Option<String>,
    pub track_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackVersion {
    pub id: String,
    pub track_id: String,
    pub version_type: String, // original, modified, remix, derivative
    pub version_name: String,
    pub file_path: String,
    pub sha256: String,
    pub notes: Option<String>,
    pub is_primary: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectUsage {
    pub id: String,
    pub track_id: String,
    pub project_name: String,
    pub project_role: Option<String>,
    pub usage_date: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub view_mode: String, // list, grid
    pub columns_json: String,
    pub sort_json: Option<String>,
    pub filters_json: Option<String>,
    pub is_default: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanFolder {
    pub id: String,
    pub folder_path: String,
    pub is_recursive: bool,
    pub last_scanned_at: Option<String>,
    pub file_count: i64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRecord {
    pub id: String,
    pub backup_path: String,
    pub backup_type: String, // data_only, full
    pub track_count: i64,
    pub size_bytes: i64,
    pub sha256: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatCapability {
    pub extension: String,
    pub format_name: String,
    pub can_import: bool,
    pub can_metadata: bool,
    pub can_playback: bool,
    pub can_waveform: bool,
    pub can_special_output: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub max_channels: u16,
    pub min_sample_rate: u32,
    pub max_sample_rate: u32,
    pub default_sample_rate: u32,
    pub supported_formats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub total_files: usize,
    pub processed_files: usize,
    pub current_file: String,
    pub added_count: usize,
    pub updated_count: usize,
    pub error_count: usize,
    pub is_complete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriteBackPreview {
    pub track_id: String,
    pub file_path: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub current_sha256: String,
    pub will_backup: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryStats {
    pub total_tracks: i64,
    pub total_duration_ms: i64,
    pub total_size_bytes: i64,
    pub material_type_distribution: Vec<(String, i64)>,
    pub format_distribution: Vec<(String, i64)>,
    pub source_distribution: Vec<(String, i64)>,
    pub total_favorites: i64,
    pub total_playlists: i64,
    pub missing_files_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PagedResult<T> {
    pub items: Vec<T>,
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub has_more: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EffectiveAlbumArtistSource {
    ExplicitAlbumArtist,
    TrackArtistUnique,
    VariousArtistsInferred,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AlbumUncertaintyReason {
    MissingAlbumArtist,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumSummary {
    pub album_id: String,
    pub title: String,
    pub is_virtual_singles: bool,
    pub effective_album_artist: Option<String>,
    pub effective_album_artist_source: EffectiveAlbumArtistSource,
    pub is_album_artist_inferred: bool,
    pub is_uncertain: bool,
    pub uncertainty_reason: Option<AlbumUncertaintyReason>,
    pub suggested_album_artist_hint: Option<String>,
    pub track_count: usize,
    pub total_duration_ms: i64,
    pub release_year: Option<u32>,
    pub release_date: Option<String>,
    pub disc_count: usize,
    pub has_cover: bool,
    pub representative_track_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumTrackItem {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub track_total: Option<u32>,
    pub disc_number: Option<u32>,
    pub disc_total: Option<u32>,
    pub release_year: Option<u32>,
    pub release_date: Option<String>,
    pub duration_ms: i64,
    pub file_path: String,
    pub format: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub channels: Option<u16>,
    pub bitrate: Option<u32>,
    pub status: String,
    pub rating: i32,
    pub has_cover: bool,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumDetail {
    pub summary: AlbumSummary,
    pub tracks: Vec<AlbumTrackItem>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArtistAlbumRole {
    AlbumArtist,
    TrackContributor,
    Both,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistSummary {
    pub artist_id: String,
    pub name: String,
    pub is_unknown_artist: bool,
    pub track_count: usize,
    pub album_count: usize,
    pub total_duration_ms: i64,
    pub has_cover: bool,
    pub representative_track_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistDetail {
    pub artist_id: String,
    pub name: String,
    pub is_unknown_artist: bool,
    pub track_count: usize,
    pub album_count: usize,
    pub total_duration_ms: i64,
    pub has_cover: bool,
    pub representative_track_id: Option<String>,
}

impl From<&ArtistSummary> for ArtistDetail {
    fn from(summary: &ArtistSummary) -> Self {
        Self {
            artist_id: summary.artist_id.clone(),
            name: summary.name.clone(),
            is_unknown_artist: summary.is_unknown_artist,
            track_count: summary.track_count,
            album_count: summary.album_count,
            total_duration_ms: summary.total_duration_ms,
            has_cover: summary.has_cover,
            representative_track_id: summary.representative_track_id.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistAlbumParticipation {
    pub album: AlbumSummary,
    pub role: ArtistAlbumRole,
    pub matched_track_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistTrackItem {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub track_total: Option<u32>,
    pub disc_number: Option<u32>,
    pub disc_total: Option<u32>,
    pub release_year: Option<u32>,
    pub release_date: Option<String>,
    pub duration_ms: i64,
    pub file_path: String,
    pub format: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub channels: Option<u16>,
    pub bitrate: Option<u32>,
    pub status: String,
    pub rating: i32,
    pub has_cover: bool,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", content = "value", rename_all = "snake_case")]
pub enum MetadataFieldPatch<T> {
    Keep,
    Clear,
    Set(T),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackMetadataPatch {
    pub album: MetadataFieldPatch<String>,
    pub album_artist: MetadataFieldPatch<String>,
    pub track_number: MetadataFieldPatch<u32>,
    pub disc_number: MetadataFieldPatch<u32>,
    pub release_year: MetadataFieldPatch<u32>,
}

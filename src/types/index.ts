export interface Track {
  id: string;
  title: string;
  artist: string | null;
  album: string | null;
  duration_ms: number;
  file_path: string;
  file_size: number;
  sha256: string;
  format: string;
  sample_rate: number | null;
  bit_depth: number | null;
  channels: number | null;
  bitrate: number | null;
  material_type: string;
  source: string;
  license_type: string;
  license_url: string | null;
  license_proof: string | null;
  ai_tool: string | null;
  ai_prompt: string | null;
  ai_date: string | null;
  rating: number;
  notes: string | null;
  status: 'normal' | 'missing' | 'unreadable' | 'pending_relocation';
  primary_version_id: string | null;
  waveform_data: string | null;
  cover_path: string | null;
  lyrics: string | null;
  play_count: number;
  last_played_at: string | null;
  created_at: string;
  updated_at: string;
  tags: Tag[];
  is_favorite: boolean;
}

export interface Tag {
  id: string;
  name: string;
  category: 'Emotion' | 'Scene' | 'Genre' | 'Custom';
  color: string;
  created_at: string;
}

export interface Playlist {
  id: string;
  name: string;
  description: string | null;
  is_smart: boolean;
  rules_json: string | null;
  cover_path: string | null;
  track_count: number;
  created_at: string;
  updated_at: string;
}

export interface TrackVersion {
  id: string;
  track_id: string;
  version_type: 'original' | 'modified' | 'remix' | 'derivative';
  version_name: string;
  file_path: string;
  sha256: string;
  notes: string | null;
  is_primary: boolean;
  created_at: string;
}

export interface ProjectUsage {
  id: string;
  track_id: string;
  project_name: string;
  project_role: string | null;
  usage_date: string;
  notes: string | null;
}

export interface WorkspaceConfig {
  id: string;
  name: string;
  icon: string;
  view_mode: 'list' | 'grid';
  columns_json: string;
  sort_json: string | null;
  filters_json: string | null;
  is_default: boolean;
  created_at: string;
}

export interface ScanFolder {
  id: string;
  folder_path: string;
  is_recursive: boolean;
  last_scanned_at: string | null;
  file_count: number;
  enabled: boolean;
}

export interface BackupRecord {
  id: string;
  backup_path: string;
  backup_type: 'data_only' | 'full';
  track_count: number;
  size_bytes: number;
  sha256: string | null;
  created_at: string;
}

export interface FormatCapability {
  extension: string;
  format_name: string;
  can_import: boolean;
  can_metadata: boolean;
  can_playback: boolean;
  can_waveform: boolean;
  can_special_output: boolean;
  notes: string;
}

export interface AudioDeviceInfo {
  name: string;
  is_default: boolean;
  max_channels: number;
  min_sample_rate: number;
  max_sample_rate: number;
  default_sample_rate: number;
  supported_formats: string[];
}

export interface LibraryStats {
  total_tracks: number;
  total_duration_ms: number;
  total_size_bytes: number;
  material_type_distribution: [string, number][];
  format_distribution: [string, number][];
  source_distribution: [string, number][];
  total_favorites: number;
  total_playlists: number;
  missing_files_count: number;
}

export interface WriteBackPreview {
  track_id: string;
  file_path: string;
  title: string;
  artist: string | null;
  album: string | null;
  current_sha256: string;
  will_backup: boolean;
}

export type NavView =
  | 'overview'
  | 'all'
  | 'folders'
  | 'playlists'
  | 'favorites'
  | 'history'
  | 'tags'
  | 'analytics'
  | 'backups'
  | 'settings'
  | 'formats';

export type RepeatMode = 'off' | 'all' | 'one';

export interface EQBand {
  freq: number;
  gain: number; // -12dB to +12dB
}

export interface WaveformBucket {
  min: number;
  max: number;
  peak: number;
  rms: number;
}

export interface ChannelWaveform {
  buckets: WaveformBucket[];
}

export interface StereoWaveform {
  left: ChannelWaveform;
  right: ChannelWaveform;
}

export interface WaveformMetadata {
  channels: number;
  sample_rate: number;
  total_samples: number;
  duration_ms: number;
  format_version: number;
  file_sha256: string;
  file_size: number;
  modified_time_ms: number;
  analyzed_at: string;
}

export interface WaveformMultiRes {
  metadata: WaveformMetadata;
  overview: StereoWaveform;
  medium: StereoWaveform;
  detail: StereoWaveform;
}

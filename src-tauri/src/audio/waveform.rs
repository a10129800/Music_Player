use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use chrono::Local;
use serde::{Deserialize, Serialize};

use super::flac::{decode_flac_streaming, probe_flac_info, FlacDecodeError};

pub const WAVEFORM_CACHE_VERSION: u32 = 2;
pub const OVERVIEW_BUCKET_COUNT: usize = 800;
pub const MEDIUM_BUCKET_COUNT: usize = 2000;
pub const DETAIL_BUCKET_COUNT: usize = 4000;

/// Helper to obtain file modification time in milliseconds since UNIX epoch.
/// Returns None if modified time cannot be determined.
pub fn get_file_mtime_ms(meta: &fs::Metadata) -> Option<u64> {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WaveformBucket {
    pub min: f32,
    pub max: f32,
    pub peak: f32,
    pub rms: f32,
}

impl Default for WaveformBucket {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 0.0,
            peak: 0.0,
            rms: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelWaveform {
    pub buckets: Vec<WaveformBucket>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StereoWaveform {
    pub left: ChannelWaveform,
    pub right: ChannelWaveform,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveformMetadata {
    pub channels: u16,
    pub sample_rate: u32,
    pub total_samples: u64,
    pub duration_ms: u64,
    pub format_version: u32,
    pub file_sha256: String,
    pub file_size: u64,
    pub modified_time_ms: u64,
    pub analyzed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveformMultiRes {
    pub metadata: WaveformMetadata,
    pub overview: StereoWaveform,
    pub medium: StereoWaveform,
    pub detail: StereoWaveform,
}

/// Accumulator for a single channel across a bucket window
struct ChannelBucketAccumulator {
    min: f32,
    max: f32,
    sum_sq: f64,
    count: usize,
}

impl ChannelBucketAccumulator {
    fn new() -> Self {
        Self {
            min: 0.0,
            max: 0.0,
            sum_sq: 0.0,
            count: 0,
        }
    }

    fn push(&mut self, sample: f32) {
        if self.count == 0 {
            self.min = sample;
            self.max = sample;
        } else {
            if sample < self.min {
                self.min = sample;
            }
            if sample > self.max {
                self.max = sample;
            }
        }
        self.sum_sq += (sample as f64) * (sample as f64);
        self.count += 1;
    }

    fn finish_and_reset(&mut self) -> WaveformBucket {
        if self.count == 0 {
            return WaveformBucket::default();
        }
        let rms = (self.sum_sq / self.count as f64).sqrt() as f32;
        let peak = self.min.abs().max(self.max.abs());
        let bucket = WaveformBucket {
            min: (self.min * 10000.0).round() / 10000.0,
            max: (self.max * 10000.0).round() / 10000.0,
            peak: (peak * 10000.0).round() / 10000.0,
            rms: (rms * 10000.0).round() / 10000.0,
        };

        self.min = 0.0;
        self.max = 0.0;
        self.sum_sq = 0.0;
        self.count = 0;
        bucket
    }
}

/// Tracker for a given resolution target (e.g. 800 buckets)
struct ResolutionTracker {
    target_buckets: usize,
    total_frames: u64,
    current_frame: u64,
    current_bucket_idx: usize,
    left_acc: ChannelBucketAccumulator,
    right_acc: ChannelBucketAccumulator,
    left_buckets: Vec<WaveformBucket>,
    right_buckets: Vec<WaveformBucket>,
}

impl ResolutionTracker {
    fn new(target_buckets: usize, total_frames: u64) -> Self {
        let total = total_frames.max(1);
        Self {
            target_buckets,
            total_frames: total,
            current_frame: 0,
            current_bucket_idx: 0,
            left_acc: ChannelBucketAccumulator::new(),
            right_acc: ChannelBucketAccumulator::new(),
            left_buckets: Vec::with_capacity(target_buckets),
            right_buckets: Vec::with_capacity(target_buckets),
        }
    }

    fn push_frame(&mut self, left: f32, right: f32) {
        let target_idx = (((self.current_frame as u128) * (self.target_buckets as u128)) / (self.total_frames as u128)) as usize;
        let target_idx = target_idx.min(self.target_buckets.saturating_sub(1));

        if target_idx > self.current_bucket_idx {
            // Finish current bucket
            let left_b = self.left_acc.finish_and_reset();
            let right_b = self.right_acc.finish_and_reset();
            self.left_buckets.push(left_b);
            self.right_buckets.push(right_b);

            // If there were skipped buckets (e.g. total_frames < target_buckets), fill them with silence
            while self.left_buckets.len() < target_idx && self.left_buckets.len() < self.target_buckets {
                self.left_buckets.push(WaveformBucket::default());
                self.right_buckets.push(WaveformBucket::default());
            }

            self.current_bucket_idx = target_idx;
        }

        self.left_acc.push(left);
        self.right_acc.push(right);
        self.current_frame += 1;
    }

    fn finalize(mut self) -> StereoWaveform {
        // Push the last active bucket
        if self.left_buckets.len() < self.target_buckets {
            let left_b = self.left_acc.finish_and_reset();
            let right_b = self.right_acc.finish_and_reset();
            self.left_buckets.push(left_b);
            self.right_buckets.push(right_b);
        }

        // Ensure exactly target_buckets elements
        while self.left_buckets.len() < self.target_buckets {
            self.left_buckets.push(WaveformBucket::default());
            self.right_buckets.push(WaveformBucket::default());
        }

        // Safety guarantee: truncate to exact target_buckets
        self.left_buckets.truncate(self.target_buckets);
        self.right_buckets.truncate(self.target_buckets);

        StereoWaveform {
            left: ChannelWaveform {
                buckets: self.left_buckets,
            },
            right: ChannelWaveform {
                buckets: self.right_buckets,
            },
        }
    }
}

/// Analyzes an audio stream in FLAC format into multi-resolution StereoWaveform
pub fn analyze_flac_waveform(
    flac_path: &Path,
    sha256: &str,
) -> Result<WaveformMultiRes, FlacDecodeError> {
    let stream_info = probe_flac_info(flac_path)?;
    let pre_meta = fs::metadata(flac_path).map_err(|e| FlacDecodeError::IoError(e.to_string()))?;
    let file_size_before = pre_meta.len();
    let mtime_before = get_file_mtime_ms(&pre_meta)
        .ok_or_else(|| FlacDecodeError::IoError("Failed to obtain file modification time".to_string()))?;

    // Use estimated or probed total frames
    let total_frames = stream_info.total_samples.unwrap_or(
        (stream_info.duration_seconds.unwrap_or(0.0) * stream_info.sample_rate as f64) as u64
    ).max(1);

    let mut overview_tracker = ResolutionTracker::new(OVERVIEW_BUCKET_COUNT, total_frames);
    let mut medium_tracker = ResolutionTracker::new(MEDIUM_BUCKET_COUNT, total_frames);
    let mut detail_tracker = ResolutionTracker::new(DETAIL_BUCKET_COUNT, total_frames);

    let decoded_info = decode_flac_streaming(flac_path, |left_chunk, right_chunk, _channels| {
        for (&l, &r) in left_chunk.iter().zip(right_chunk.iter()) {
            overview_tracker.push_frame(l, r);
            medium_tracker.push_frame(l, r);
            detail_tracker.push_frame(l, r);
        }
        true
    })?;

    // Post-analysis file integrity check: verify file was not modified during decoding
    let post_meta = fs::metadata(flac_path).map_err(|e| FlacDecodeError::IoError(e.to_string()))?;
    let file_size_after = post_meta.len();
    let mtime_after = get_file_mtime_ms(&post_meta)
        .ok_or_else(|| FlacDecodeError::IoError("Failed to obtain post-analysis file modification time".to_string()))?;

    if file_size_before != file_size_after || mtime_before != mtime_after {
        return Err(FlacDecodeError::CorruptedFile(
            "Audio file was modified during waveform analysis; analysis aborted".to_string(),
        ));
    }

    let actual_total_samples = decoded_info.total_samples.unwrap_or(total_frames);
    let duration_ms = ((actual_total_samples as f64 / decoded_info.sample_rate as f64) * 1000.0) as u64;

    let metadata = WaveformMetadata {
        channels: decoded_info.channels,
        sample_rate: decoded_info.sample_rate,
        total_samples: actual_total_samples,
        duration_ms,
        format_version: WAVEFORM_CACHE_VERSION,
        file_sha256: sha256.to_string(),
        file_size: file_size_before,
        modified_time_ms: mtime_before,
        analyzed_at: Local::now().to_rfc3339(),
    };

    Ok(WaveformMultiRes {
        metadata,
        overview: overview_tracker.finalize(),
        medium: medium_tracker.finalize(),
        detail: detail_tracker.finalize(),
    })
}

// -------------------------------------------------------------
// Waveform Cache System
// -------------------------------------------------------------

pub struct WaveformCacheManager {
    cache_dir: PathBuf,
}

impl WaveformCacheManager {
    pub fn new(app_data_dir: &Path) -> Self {
        let cache_dir = app_data_dir.join("cache").join("waveforms");
        fs::create_dir_all(&cache_dir).ok();
        Self { cache_dir }
    }

    fn get_cache_path(&self, track_id: &str) -> PathBuf {
        self.cache_dir.join(format!("{}.waveform.json", track_id))
    }

    /// Reads cache if valid and uncorrupted; otherwise returns None in a single pass
    pub fn load_cached(
        &self,
        track_id: &str,
        audio_path: &Path,
        expected_sha256: &str,
    ) -> Option<WaveformMultiRes> {
        let cache_path = self.get_cache_path(track_id);
        if !cache_path.exists() {
            return None;
        }

        let audio_meta = fs::metadata(audio_path).ok()?;
        // Conservative policy: if modification time cannot be obtained, do not treat cache as valid
        let current_mtime_ms = get_file_mtime_ms(&audio_meta)?;

        let file = File::open(&cache_path).ok()?;
        let reader = BufReader::new(file);
        let cached: WaveformMultiRes = serde_json::from_reader(reader).ok()?;

        // Cache Invalidation Rules:
        // 1. Format version must match
        // 2. File size must match
        // 3. File modification time (ms) must match exact recorded timestamp
        // 4. File SHA256 must match
        // 5. Waveform data must be populated
        if cached.metadata.format_version == WAVEFORM_CACHE_VERSION
            && cached.metadata.file_size == audio_meta.len()
            && cached.metadata.modified_time_ms == current_mtime_ms
            && cached.metadata.file_sha256 == expected_sha256
            && !cached.overview.left.buckets.is_empty()
        {
            Some(cached)
        } else {
            None
        }
    }

    /// Checks if a valid, uncorrupted, matching cache exists for the given audio file
    pub fn is_cache_valid(&self, track_id: &str, audio_path: &Path, expected_sha256: &str) -> bool {
        self.load_cached(track_id, audio_path, expected_sha256).is_some()
    }

    /// Saves multi-resolution waveform data atomically using a `.tmp` file and rename
    pub fn save_cached(
        &self,
        track_id: &str,
        waveform: &WaveformMultiRes,
    ) -> Result<PathBuf, String> {
        fs::create_dir_all(&self.cache_dir).map_err(|e| e.to_string())?;

        let final_path = self.get_cache_path(track_id);
        let tmp_path = self.cache_dir.join(format!("{}.tmp.{}", track_id, uuid::Uuid::new_v4()));

        let file = File::create(&tmp_path).map_err(|e| format!("Failed to create tmp cache file: {}", e))?;
        let mut writer = BufWriter::new(file);

        serde_json::to_writer(&mut writer, waveform)
            .map_err(|e| format!("Failed to serialize waveform JSON: {}", e))?;
        writer.flush().map_err(|e| format!("Failed to flush cache write: {}", e))?;
        drop(writer);

        // Atomic replace
        if let Err(e) = fs::rename(&tmp_path, &final_path) {
            // Cleanup tmp on error
            fs::remove_file(&tmp_path).ok();
            return Err(format!("Atomic rename failed for waveform cache: {}", e));
        }

        Ok(final_path)
    }

    /// Invalidate/remove cache for a given track
    pub fn remove_cache(&self, track_id: &str) {
        let cache_path = self.get_cache_path(track_id);
        if cache_path.exists() {
            fs::remove_file(cache_path).ok();
        }
    }
}

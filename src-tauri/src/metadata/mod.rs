use chrono::{Local, NaiveDate};
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType, TaggedFile, TaggedFileExt};
use lofty::flac::FlacFile;
use lofty::ogg::{OpusFile, SpeexFile, VorbisComments, VorbisFile};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey, Tag, TagExt};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileFingerprint {
    pub size: u64,
    pub mtime_ms: Option<i64>,
}

impl FileFingerprint {
    pub fn from_metadata(meta: &fs::Metadata) -> Self {
        Self {
            size: meta.len(),
            mtime_ms: system_time_to_unix_ms(meta.modified().ok()),
        }
    }

    pub fn sqlite_file_size(&self) -> Result<i64, String> {
        u64_to_sqlite_i64(self.size)
    }
}

pub fn u64_to_sqlite_i64(value: u64) -> Result<i64, String> {
    i64::try_from(value).map_err(|_| {
        format!(
            "File size {} exceeds SQLite signed 64-bit integer range (max {})",
            value,
            i64::MAX
        )
    })
}

pub fn system_time_to_unix_ms(time: Option<std::time::SystemTime>) -> Option<i64> {
    let t = time?;
    match t.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_millis()).ok(),
        Err(err) => i64::try_from(err.duration().as_millis())
            .ok()
            .and_then(|ms| ms.checked_neg()),
    }
}

pub fn is_metadata_stale(existing: &crate::db::TrackScanState, current: &FileFingerprint) -> bool {
    if existing
        .metadata_scanned_at
        .as_deref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        return true;
    }

    if u64::try_from(existing.file_size).ok() != Some(current.size) {
        return true;
    }

    if existing.file_modified_time_ms != current.mtime_ms {
        return true;
    }

    false
}

pub struct ExtractedMetadata {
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
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub channels: Option<u16>,
    pub bitrate: Option<u32>,
    pub format: String,
    pub file_size: i64,
    pub file_modified_time_ms: Option<i64>,
    pub metadata_scanned_at: Option<String>,
    pub sha256: String,
    pub cover_data_base64: Option<String>,
    pub lyrics: Option<String>,
}

fn non_empty_trimmed(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn parse_positive_u32(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let val = trimmed.parse::<u32>().ok()?;
    if val == 0 { None } else { Some(val) }
}

pub fn parse_slash_pair(raw: &str) -> (Option<u32>, Option<u32>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    if let Some((left, right)) = trimmed.split_once('/') {
        if right.contains('/') {
            return (None, None);
        }
        let left_trim = left.trim();
        let right_trim = right.trim();

        let left_syntax_ok = left_trim.is_empty() || left_trim.bytes().all(|b| b.is_ascii_digit());
        let right_syntax_ok =
            right_trim.is_empty() || right_trim.bytes().all(|b| b.is_ascii_digit());

        if !left_syntax_ok || !right_syntax_ok {
            return (None, None);
        }

        (
            parse_positive_u32(left_trim),
            parse_positive_u32(right_trim),
        )
    } else {
        (parse_positive_u32(trimmed), None)
    }
}

pub fn resolve_number_and_total(
    number_raw: Option<&str>,
    primary_total_raw: Option<&str>,
    fallback_total_raw: Option<&str>,
) -> (Option<u32>, Option<u32>) {
    let (num, slash_total) = number_raw.map(parse_slash_pair).unwrap_or((None, None));

    let primary_trimmed = primary_total_raw.map(str::trim).filter(|s| !s.is_empty());
    let fallback_trimmed = fallback_total_raw.map(str::trim).filter(|s| !s.is_empty());

    let total = if let Some(primary) = primary_trimmed {
        parse_positive_u32(primary)
    } else if let Some(fallback) = fallback_trimmed {
        parse_positive_u32(fallback)
    } else {
        slash_total
    };

    (num, total)
}

pub fn parse_release_date(raw: &str) -> (Option<u32>, Option<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (None, None);
    }

    let parts: Vec<&str> = trimmed.split('-').collect();
    match parts.as_slice() {
        [y_str] => {
            if y_str.len() != 4 || !y_str.bytes().all(|b| b.is_ascii_digit()) {
                return (None, None);
            }
            let Ok(year) = y_str.parse::<u32>() else {
                return (None, None);
            };
            if !(1000..=9999).contains(&year) {
                return (None, None);
            }
            (Some(year), Some(format!("{:04}", year)))
        }
        [y_str, m_str] => {
            if y_str.len() != 4
                || m_str.len() != 2
                || !y_str.bytes().all(|b| b.is_ascii_digit())
                || !m_str.bytes().all(|b| b.is_ascii_digit())
            {
                return (None, None);
            }
            let (Ok(year), Ok(month)) = (y_str.parse::<u32>(), m_str.parse::<u32>()) else {
                return (None, None);
            };
            if !(1000..=9999).contains(&year) || !(1..=12).contains(&month) {
                return (None, None);
            }
            (Some(year), Some(format!("{:04}-{:02}", year, month)))
        }
        [y_str, m_str, d_str] => {
            if y_str.len() != 4
                || m_str.len() != 2
                || d_str.len() != 2
                || !y_str.bytes().all(|b| b.is_ascii_digit())
                || !m_str.bytes().all(|b| b.is_ascii_digit())
                || !d_str.bytes().all(|b| b.is_ascii_digit())
            {
                return (None, None);
            }
            let (Ok(year), Ok(month), Ok(day)) = (
                y_str.parse::<u32>(),
                m_str.parse::<u32>(),
                d_str.parse::<u32>(),
            ) else {
                return (None, None);
            };
            if !(1000..=9999).contains(&year) {
                return (None, None);
            }
            if NaiveDate::from_ymd_opt(year as i32, month, day).is_none() {
                return (None, None);
            }
            (
                Some(year),
                Some(format!("{:04}-{:02}-{:02}", year, month, day)),
            )
        }
        _ => (None, None),
    }
}

#[derive(Default)]
struct ExtendedTagFields {
    album_artist: Option<String>,
    track_number: Option<u32>,
    track_total: Option<u32>,
    disc_number: Option<u32>,
    disc_total: Option<u32>,
    release_year: Option<u32>,
    release_date: Option<String>,
}

fn first_non_empty_vorbis<'a>(vc: &'a VorbisComments, key: &'a str) -> Option<&'a str> {
    vc.get_all(key).map(str::trim).find(|s| !s.is_empty())
}

fn extract_from_vorbis_comments(vc: &VorbisComments) -> ExtendedTagFields {
    let album_artist = first_non_empty_vorbis(vc, "ALBUMARTIST").map(|s| s.to_string());

    let (track_number, track_total) = resolve_number_and_total(
        first_non_empty_vorbis(vc, "TRACKNUMBER"),
        first_non_empty_vorbis(vc, "TRACKTOTAL"),
        first_non_empty_vorbis(vc, "TOTALTRACKS"),
    );

    let (disc_number, disc_total) = resolve_number_and_total(
        first_non_empty_vorbis(vc, "DISCNUMBER"),
        first_non_empty_vorbis(vc, "DISCTOTAL"),
        first_non_empty_vorbis(vc, "TOTALDISCS"),
    );

    let date_candidate = first_non_empty_vorbis(vc, "RELEASEDATE")
        .or_else(|| first_non_empty_vorbis(vc, "DATE"))
        .or_else(|| first_non_empty_vorbis(vc, "YEAR"));

    let (release_year, release_date) = date_candidate
        .map(parse_release_date)
        .unwrap_or((None, None));

    ExtendedTagFields {
        album_artist,
        track_number,
        track_total,
        disc_number,
        disc_total,
        release_year,
        release_date,
    }
}

fn first_non_empty_item<'a>(tag: &'a Tag, key: &'a ItemKey) -> Option<&'a str> {
    tag.get_strings(key).map(str::trim).find(|s| !s.is_empty())
}

fn extract_from_generic_tag(tag: &Tag) -> ExtendedTagFields {
    let album_artist = first_non_empty_item(tag, &ItemKey::AlbumArtist).map(|s| s.to_string());

    let (track_number, track_total) = resolve_number_and_total(
        first_non_empty_item(tag, &ItemKey::TrackNumber),
        first_non_empty_item(tag, &ItemKey::TrackTotal),
        None,
    );

    let (disc_number, disc_total) = resolve_number_and_total(
        first_non_empty_item(tag, &ItemKey::DiscNumber),
        first_non_empty_item(tag, &ItemKey::DiscTotal),
        None,
    );

    let date_candidate = first_non_empty_item(tag, &ItemKey::ReleaseDate)
        .or_else(|| first_non_empty_item(tag, &ItemKey::RecordingDate))
        .or_else(|| first_non_empty_item(tag, &ItemKey::Year));

    let (release_year, release_date) = date_candidate
        .map(parse_release_date)
        .unwrap_or((None, None));

    ExtendedTagFields {
        album_artist,
        track_number,
        track_total,
        disc_number,
        disc_total,
        release_year,
        release_date,
    }
}

enum LoadedAudioFile {
    Tagged(TaggedFile, Option<ExtendedTagFields>),
}

fn load_audio_with_lofty(path: &Path) -> Result<LoadedAudioFile, String> {
    let probe = Probe::open(path)
        .map_err(|e| format!("Probe open failed: {}", e))?
        .guess_file_type()
        .map_err(|e| format!("Probe guess_file_type failed: {}", e))?;

    let f_ty = probe.file_type();
    let parse_options = ParseOptions::new();

    match f_ty {
        Some(FileType::Flac) => {
            let mut reader = BufReader::new(
                File::open(path).map_err(|e| format!("Cannot open FLAC file: {}", e))?,
            );
            let flac_file = FlacFile::read_from(&mut reader, parse_options)
                .map_err(|e| format!("FLAC read failed: {}", e))?;
            let ext_fields = flac_file
                .vorbis_comments()
                .map(extract_from_vorbis_comments);
            Ok(LoadedAudioFile::Tagged(flac_file.into(), ext_fields))
        }
        Some(FileType::Vorbis) => {
            let mut reader = BufReader::new(
                File::open(path).map_err(|e| format!("Cannot open Vorbis file: {}", e))?,
            );
            let vorbis_file = VorbisFile::read_from(&mut reader, parse_options)
                .map_err(|e| format!("Vorbis read failed: {}", e))?;
            let ext_fields = extract_from_vorbis_comments(vorbis_file.vorbis_comments());
            Ok(LoadedAudioFile::Tagged(
                vorbis_file.into(),
                Some(ext_fields),
            ))
        }
        Some(FileType::Opus) => {
            let mut reader = BufReader::new(
                File::open(path).map_err(|e| format!("Cannot open Opus file: {}", e))?,
            );
            let opus_file = OpusFile::read_from(&mut reader, parse_options)
                .map_err(|e| format!("Opus read failed: {}", e))?;
            let ext_fields = extract_from_vorbis_comments(opus_file.vorbis_comments());
            Ok(LoadedAudioFile::Tagged(opus_file.into(), Some(ext_fields)))
        }
        Some(FileType::Speex) => {
            let mut reader = BufReader::new(
                File::open(path).map_err(|e| format!("Cannot open Speex file: {}", e))?,
            );
            let speex_file = SpeexFile::read_from(&mut reader, parse_options)
                .map_err(|e| format!("Speex read failed: {}", e))?;
            let ext_fields = extract_from_vorbis_comments(speex_file.vorbis_comments());
            Ok(LoadedAudioFile::Tagged(speex_file.into(), Some(ext_fields)))
        }
        _ => {
            let tagged_file = probe
                .read()
                .map_err(|e| format!("Tag read failed: {}", e))?;
            Ok(LoadedAudioFile::Tagged(tagged_file, None))
        }
    }
}

pub fn calculate_sha256(path: &Path) -> Result<String, String> {
    let mut file =
        fs::File::open(path).map_err(|e| format!("Cannot open file for SHA-256: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];

    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|e| format!("Read error: {}", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }

    Ok(hex::encode(hasher.finalize()))
}

pub fn extract_metadata(path: &Path) -> Result<ExtractedMetadata, String> {
    let file_metadata =
        fs::metadata(path).map_err(|e| format!("Cannot read file metadata: {}", e))?;
    let fingerprint = FileFingerprint::from_metadata(&file_metadata);
    let file_size = fingerprint.sqlite_file_size()?;
    let file_modified_time_ms = fingerprint.mtime_ms;
    let sha256 = calculate_sha256(path)?;

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_uppercase();

    // Default title from file stem
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string();

    match load_audio_with_lofty(path) {
        Ok(LoadedAudioFile::Tagged(tagged_file, vorbis_extended)) => {
            let props = tagged_file.properties();
            let duration_ms = props.duration().as_millis() as i64;
            let sample_rate = props.sample_rate();
            let bit_depth = props.bit_depth();
            let channels = props.channels().map(|c| c as u16);
            let bitrate = props.audio_bitrate();

            let tag = tagged_file
                .primary_tag()
                .or_else(|| tagged_file.first_tag());

            let mut title = fallback_title;
            let mut artist = None;
            let mut album = None;
            let mut cover_data_base64 = None;
            let lyrics = None;

            if let Some(t) = tag {
                if let Some(val) = t.title().as_deref().and_then(non_empty_trimmed) {
                    title = val;
                }
                if let Some(val) = t.artist().as_deref().and_then(non_empty_trimmed) {
                    artist = Some(val);
                }
                if let Some(val) = t.album().as_deref().and_then(non_empty_trimmed) {
                    album = Some(val);
                }

                // Check for embedded picture
                if let Some(pic) = t.pictures().first() {
                    let mime = pic.mime_type().unwrap_or(&lofty::picture::MimeType::Jpeg);
                    let mime_str = match mime {
                        lofty::picture::MimeType::Png => "image/png",
                        _ => "image/jpeg",
                    };
                    let b64 = format!(
                        "data:{};base64,{}",
                        mime_str,
                        base64::Engine::encode(
                            &base64::engine::general_purpose::STANDARD,
                            pic.data()
                        )
                    );
                    cover_data_base64 = Some(b64);
                }
            }

            let ext_fields = vorbis_extended
                .or_else(|| tag.map(extract_from_generic_tag))
                .unwrap_or_default();

            Ok(ExtractedMetadata {
                title,
                artist,
                album,
                album_artist: ext_fields.album_artist,
                track_number: ext_fields.track_number,
                track_total: ext_fields.track_total,
                disc_number: ext_fields.disc_number,
                disc_total: ext_fields.disc_total,
                release_year: ext_fields.release_year,
                release_date: ext_fields.release_date,
                duration_ms,
                sample_rate,
                bit_depth,
                channels,
                bitrate,
                format: ext,
                file_size,
                file_modified_time_ms,
                metadata_scanned_at: Some(Local::now().to_rfc3339()),
                sha256,
                cover_data_base64,
                lyrics,
            })
        }
        Err(_) => Ok(ExtractedMetadata {
            title: fallback_title,
            artist: None,
            album: None,
            album_artist: None,
            track_number: None,
            track_total: None,
            disc_number: None,
            disc_total: None,
            release_year: None,
            release_date: None,
            duration_ms: 0,
            sample_rate: None,
            bit_depth: None,
            channels: None,
            bitrate: None,
            format: ext,
            file_size,
            file_modified_time_ms,
            metadata_scanned_at: None,
            sha256,
            cover_data_base64: None,
            lyrics: None,
        }),
    }
}

pub fn safe_write_back(
    file_path: &Path,
    title: &str,
    artist: Option<&str>,
    album: Option<&str>,
) -> Result<String, String> {
    if !file_path.exists() {
        return Err(format!("File does not exist: {:?}", file_path));
    }

    // Step 1: Create backup before write-back
    let backup_path = file_path.with_extension(format!(
        "{}.bak",
        file_path.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    fs::copy(file_path, &backup_path)
        .map_err(|e| format!("Failed to create backup before write-back: {}", e))?;

    // Step 2: Attempt tag update
    let update_result = (|| -> Result<(), String> {
        let mut tagged_file = Probe::open(file_path)
            .map_err(|e| format!("Probe open failed: {}", e))?
            .read()
            .map_err(|e| format!("Probe read failed: {}", e))?;

        let has_primary = tagged_file.primary_tag_mut().is_some();
        let tag = if has_primary {
            tagged_file.primary_tag_mut()
        } else {
            tagged_file.first_tag_mut()
        };

        if let Some(tag) = tag {
            tag.set_title(title.to_string());
            if let Some(a) = artist {
                tag.set_artist(a.to_string());
            }
            if let Some(al) = album {
                tag.set_album(al.to_string());
            }
            tag.save_to_path(file_path, lofty::config::WriteOptions::default())
                .map_err(|e| format!("Tag save failed: {}", e))?;
        } else {
            let mut new_tag = lofty::tag::Tag::new(tagged_file.primary_tag_type());
            new_tag.set_title(title.to_string());
            if let Some(a) = artist {
                new_tag.set_artist(a.to_string());
            }
            if let Some(al) = album {
                new_tag.set_album(al.to_string());
            }
            new_tag
                .save_to_path(file_path, lofty::config::WriteOptions::default())
                .map_err(|e| format!("Tag save failed: {}", e))?;
        }
        Ok(())
    })();

    // Step 3: Verify or rollback
    match update_result {
        Ok(_) => {
            // Verify file can still be read
            match Probe::open(file_path).and_then(|p| p.read()) {
                Ok(_) => {
                    // Success! Remove temporary backup and compute new SHA-256
                    fs::remove_file(&backup_path).ok();
                    let new_sha256 = calculate_sha256(file_path)?;
                    Ok(new_sha256)
                }
                Err(verify_err) => {
                    // Verification failed! Restore backup
                    fs::copy(&backup_path, file_path).ok();
                    fs::remove_file(&backup_path).ok();
                    Err(format!(
                        "Verification failed after write: {}. Original restored.",
                        verify_err
                    ))
                }
            }
        }
        Err(e) => {
            // Restore from backup
            fs::copy(&backup_path, file_path).ok();
            fs::remove_file(&backup_path).ok();
            Err(format!("Write-back failed: {}. Original restored.", e))
        }
    }
}

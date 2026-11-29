use std::fs;
use std::io::Read;
use std::path::Path;
use lofty::prelude::*;
use lofty::probe::Probe;
use sha2::{Digest, Sha256};

pub struct ExtractedMetadata {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: i64,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub channels: Option<u16>,
    pub bitrate: Option<u32>,
    pub format: String,
    pub file_size: i64,
    pub sha256: String,
    pub cover_data_base64: Option<String>,
    pub lyrics: Option<String>,
}

pub fn calculate_sha256(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("Cannot open file for SHA-256: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];

    loop {
        let n = file.read(&mut buffer).map_err(|e| format!("Read error: {}", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }

    Ok(hex::encode(hasher.finalize()))
}

pub fn extract_metadata(path: &Path) -> Result<ExtractedMetadata, String> {
    let file_metadata = fs::metadata(path).map_err(|e| format!("Cannot read file metadata: {}", e))?;
    let file_size = file_metadata.len() as i64;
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

    match Probe::open(path) {
        Ok(probe) => match probe.read() {
            Ok(tagged_file) => {
                let props = tagged_file.properties();
                let duration_ms = props.duration().as_millis() as i64;
                let sample_rate = props.sample_rate();
                let bit_depth = props.bit_depth();
                let channels = props.channels().map(|c| c as u16);
                let bitrate = props.audio_bitrate();

                let tag = tagged_file.primary_tag().or_else(|| tagged_file.first_tag());

                let mut title = fallback_title;
                let mut artist = None;
                let mut album = None;
                let mut cover_data_base64 = None;
                let lyrics = None;

                if let Some(t) = tag {
                    if let Some(val) = t.title() {
                        if !val.trim().is_empty() {
                            title = val.trim().to_string();
                        }
                    }
                    if let Some(val) = t.artist() {
                        if !val.trim().is_empty() {
                            artist = Some(val.trim().to_string());
                        }
                    }
                    if let Some(val) = t.album() {
                        if !val.trim().is_empty() {
                            album = Some(val.trim().to_string());
                        }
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
                            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, pic.data())
                        );
                        cover_data_base64 = Some(b64);
                    }
                }

                Ok(ExtractedMetadata {
                    title,
                    artist,
                    album,
                    duration_ms,
                    sample_rate,
                    bit_depth,
                    channels,
                    bitrate,
                    format: ext,
                    file_size,
                    sha256,
                    cover_data_base64,
                    lyrics,
                })
            }
            Err(_) => {
                // Return basic info without deep tags
                Ok(ExtractedMetadata {
                    title: fallback_title,
                    artist: None,
                    album: None,
                    duration_ms: 0,
                    sample_rate: None,
                    bit_depth: None,
                    channels: None,
                    bitrate: None,
                    format: ext,
                    file_size,
                    sha256,
                    cover_data_base64: None,
                    lyrics: None,
                })
            }
        },
        Err(_) => Ok(ExtractedMetadata {
            title: fallback_title,
            artist: None,
            album: None,
            duration_ms: 0,
            sample_rate: None,
            bit_depth: None,
            channels: None,
            bitrate: None,
            format: ext,
            file_size,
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
    fs::copy(file_path, &backup_path).map_err(|e| format!("Failed to create backup before write-back: {}", e))?;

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
            new_tag.save_to_path(file_path, lofty::config::WriteOptions::default())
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
                    Err(format!("Verification failed after write: {}. Original restored.", verify_err))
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

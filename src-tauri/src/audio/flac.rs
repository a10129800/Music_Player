use std::fs::File;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_FLAC, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::default::{get_codecs, get_probe};

#[derive(Debug, Clone)]
pub struct AudioStreamInfo {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: Option<u32>,
    pub total_samples: Option<u64>,
    pub duration_seconds: Option<f64>,
}

#[derive(Debug)]
pub enum FlacDecodeError {
    FileNotFound(String),
    UnsupportedFormat(String),
    CorruptedFile(String),
    IoError(String),
    DecoderError(String),
    NoAudioTrack,
}

impl std::fmt::Display for FlacDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FlacDecodeError::FileNotFound(p) => write!(f, "File not found: {}", p),
            FlacDecodeError::UnsupportedFormat(e) => write!(f, "Unsupported format: {}", e),
            FlacDecodeError::CorruptedFile(e) => write!(f, "Corrupted FLAC file: {}", e),
            FlacDecodeError::IoError(e) => write!(f, "IO error: {}", e),
            FlacDecodeError::DecoderError(e) => write!(f, "Decoder error: {}", e),
            FlacDecodeError::NoAudioTrack => write!(f, "No supported audio track found in FLAC"),
        }
    }
}

impl std::error::Error for FlacDecodeError {}

/// Probe and read stream info from a FLAC file without decoding all audio packets
pub fn probe_flac_info(path: &Path) -> Result<AudioStreamInfo, FlacDecodeError> {
    if !path.exists() {
        return Err(FlacDecodeError::FileNotFound(path.to_string_lossy().to_string()));
    }

    let file = File::open(path).map_err(|e| FlacDecodeError::IoError(e.to_string()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("flac");

    let probed = get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| FlacDecodeError::UnsupportedFormat(e.to_string()))?;

    let format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec == CODEC_TYPE_FLAC)
        .or_else(|| format.default_track())
        .ok_or(FlacDecodeError::NoAudioTrack)?;

    let params = &track.codec_params;
    let channels = params.channels.map(|c| c.count() as u16).unwrap_or(2);
    let sample_rate = params.sample_rate.unwrap_or(44100);
    let bits_per_sample = params.bits_per_sample;
    let total_samples = params.n_frames;
    let duration_seconds = total_samples.map(|frames| frames as f64 / sample_rate as f64);

    Ok(AudioStreamInfo {
        channels,
        sample_rate,
        bits_per_sample,
        total_samples,
        duration_seconds,
    })
}

/// Decodes FLAC file in streaming chunks and passes blocks of normalized f32 samples to a callback.
/// The callback receives `(left_samples: &[f32], right_samples: &[f32], channel_count: u16)`.
/// For mono audio, `right_samples` will mirror `left_samples`.
/// For stereo audio, left and right channels are strictly separated and NOT mixed down.
pub fn decode_flac_streaming<F>(
    path: &Path,
    mut on_pcm_chunk: F,
) -> Result<AudioStreamInfo, FlacDecodeError>
where
    F: FnMut(&[f32], &[f32], u16) -> bool, // returns false to abort/cancel
{
    if !path.exists() {
        return Err(FlacDecodeError::FileNotFound(path.to_string_lossy().to_string()));
    }

    let file = File::open(path).map_err(|e| FlacDecodeError::IoError(e.to_string()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("flac");

    let probed = get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| FlacDecodeError::UnsupportedFormat(e.to_string()))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec == CODEC_TYPE_FLAC)
        .or_else(|| format.default_track())
        .ok_or(FlacDecodeError::NoAudioTrack)?;

    let track_id = track.id;
    let params = track.codec_params.clone();
    let channels = params.channels.map(|c| c.count() as u16).unwrap_or(2);
    let sample_rate = params.sample_rate.unwrap_or(44100);
    let bits_per_sample = params.bits_per_sample;
    let mut total_decoded_frames: u64 = 0;

    let mut decoder = get_codecs()
        .make(&params, &DecoderOptions::default())
        .map_err(|e| FlacDecodeError::DecoderError(e.to_string()))?;

    // Pre-allocated buffers for planar channel extraction
    let mut left_buf: Vec<f32> = Vec::with_capacity(4096);
    let mut right_buf: Vec<f32> = Vec::with_capacity(4096);
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => {
                return Err(FlacDecodeError::CorruptedFile(e.to_string()));
            }
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let num_frames = decoded.frames();
                if num_frames == 0 {
                    continue;
                }
                total_decoded_frames += num_frames as u64;

                // Ensure sample buffer is initialized
                if sample_buf.is_none() {
                    sample_buf = Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
                }

                if let Some(buf) = sample_buf.as_mut() {
                    buf.copy_interleaved_ref(decoded);
                    let samples = buf.samples();
                    let ch_count = spec.channels.count();

                    left_buf.clear();
                    right_buf.clear();

                    if ch_count >= 2 {
                        // Stereo or multi-channel: strictly separate channel 0 and channel 1
                        for frame in samples.chunks_exact(ch_count) {
                            left_buf.push(frame[0]);
                            right_buf.push(frame[1]);
                        }
                    } else if ch_count == 1 {
                        // Mono: mirror single channel to both left and right for analysis
                        for &sample in samples {
                            left_buf.push(sample);
                            right_buf.push(sample);
                        }
                    }

                    // Feed chunk to accumulator. If callback returns false, gracefully cancel.
                    let continue_decoding = on_pcm_chunk(&left_buf, &right_buf, channels);
                    if !continue_decoding {
                        break;
                    }
                }
            }
            Err(SymphoniaError::DecodeError(e)) => {
                eprintln!("Recoverable decode warning in FLAC frame: {}", e);
                continue;
            }
            Err(e) => {
                return Err(FlacDecodeError::DecoderError(e.to_string()));
            }
        }
    }

    let duration_seconds = Some(total_decoded_frames as f64 / sample_rate as f64);

    Ok(AudioStreamInfo {
        channels,
        sample_rate,
        bits_per_sample,
        total_samples: Some(total_decoded_frames),
        duration_seconds,
    })
}

fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn flac_crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn encode_utf8_frame_num(num: u64, out: &mut Vec<u8>) {
    if num < 0x80 {
        out.push(num as u8);
    } else if num < 0x800 {
        out.push((0xC0 | (num >> 6)) as u8);
        out.push((0x80 | (num & 0x3F)) as u8);
    } else if num < 0x10000 {
        out.push((0xE0 | (num >> 12)) as u8);
        out.push((0x80 | ((num >> 6) & 0x3F)) as u8);
        out.push((0x80 | (num & 0x3F)) as u8);
    } else {
        out.push((0xF0 | (num >> 18)) as u8);
        out.push((0x80 | ((num >> 12) & 0x3F)) as u8);
        out.push((0x80 | ((num >> 6) & 0x3F)) as u8);
        out.push((0x80 | (num & 0x3F)) as u8);
    }
}

/// Generates a synthetic, valid 16-bit 44.1kHz stereo FLAC file with Verbatim subframes.
/// Left channel contains a 440Hz tone; Right channel contains an 880Hz tone.
pub fn create_synthetic_stereo_flac(path: &Path, num_frames: usize) -> std::io::Result<()> {
    let block_size = 192u16;
    let total_samples = (block_size as u64) * (num_frames as u64);
    let sample_rate = 44100u32;

    let mut buf = Vec::new();
    // 1. Magic
    buf.extend_from_slice(b"fLaC");

    // 2. STREAMINFO header: last metadata block (0x80), length 34 (0x00, 0x00, 0x22)
    buf.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]);

    let mut sinfo = Vec::new();
    sinfo.extend_from_slice(&block_size.to_be_bytes()); // min block size
    sinfo.extend_from_slice(&block_size.to_be_bytes()); // max block size
    sinfo.extend_from_slice(&[0x00, 0x00, 0x00]); // min frame size
    sinfo.extend_from_slice(&[0x00, 0x00, 0x00]); // max frame size

    // 20 bits sample rate (44100), 3 bits channels-1 (1), 5 bits bps-1 (15), 36 bits total_samples
    let b0 = ((sample_rate >> 12) & 0xFF) as u8;
    let b1 = ((sample_rate >> 4) & 0xFF) as u8;
    let b2 = (((sample_rate & 0x0F) << 4) | (1 << 1) | ((15 >> 4) & 0x01)) as u8;
    let b3 = (((15 & 0x0F) << 4) | (((total_samples >> 32) & 0x0F) as u8)) as u8;
    let b4_7 = (total_samples as u32).to_be_bytes();
    sinfo.extend_from_slice(&[b0, b1, b2, b3]);
    sinfo.extend_from_slice(&b4_7);
    sinfo.extend_from_slice(&[0u8; 16]); // MD5

    buf.extend_from_slice(&sinfo);

    // 3. Audio Frames
    for frame_idx in 0..num_frames {
        let mut frame_body = Vec::new();
        // 0xFF, 0xF8 (sync code), 0x19 (192 samples, 44.1kHz), 0x18 (2ch, 16bit)
        frame_body.extend_from_slice(&[0xFF, 0xF8, 0x19, 0x18]);
        encode_utf8_frame_num(frame_idx as u64, &mut frame_body);
        let c8 = flac_crc8(&frame_body);
        frame_body.push(c8);

        // Subframe 0 (Left): 440 Hz
        frame_body.push(0x02); // SUBFRAME_VERBATIM
        for i in 0..block_size {
            let t = (frame_idx as f64 * block_size as f64 + i as f64) / sample_rate as f64;
            let val = ((2.0 * std::f64::consts::PI * 440.0 * t).sin() * 20000.0) as i16;
            frame_body.extend_from_slice(&val.to_be_bytes());
        }

        // Subframe 1 (Right): 880 Hz
        frame_body.push(0x02); // SUBFRAME_VERBATIM
        for i in 0..block_size {
            let t = (frame_idx as f64 * block_size as f64 + i as f64) / sample_rate as f64;
            let val = ((2.0 * std::f64::consts::PI * 880.0 * t).sin() * 12000.0) as i16;
            frame_body.extend_from_slice(&val.to_be_bytes());
        }

        let c16 = flac_crc16(&frame_body);
        frame_body.extend_from_slice(&c16.to_be_bytes());
        buf.extend_from_slice(&frame_body);
    }

    std::fs::write(path, buf)
}

/// Generates a realistic musical stereo FLAC file playable by standard media players.
/// Left channel contains musical arpeggios (C4, E4, G4, C5) with decay envelope;
/// Right channel contains bass accompaniment (C3, G3) with dynamic modulation.
pub fn create_musical_stereo_flac(path: &Path, duration_sec: f64) -> std::io::Result<()> {
    let block_size = 192u16;
    let sample_rate = 44100u32;
    let num_frames = ((sample_rate as f64 * duration_sec) / block_size as f64).floor() as usize;
    let total_samples = (block_size as u64) * (num_frames as u64);

    let mut buf = Vec::new();
    buf.extend_from_slice(b"fLaC");

    // STREAMINFO header
    buf.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]);

    let mut sinfo = Vec::new();
    sinfo.extend_from_slice(&block_size.to_be_bytes());
    sinfo.extend_from_slice(&block_size.to_be_bytes());
    sinfo.extend_from_slice(&[0x00, 0x00, 0x00]);
    sinfo.extend_from_slice(&[0x00, 0x00, 0x00]);

    let b0 = ((sample_rate >> 12) & 0xFF) as u8;
    let b1 = ((sample_rate >> 4) & 0xFF) as u8;
    let b2 = (((sample_rate & 0x0F) << 4) | (1 << 1) | ((15 >> 4) & 0x01)) as u8;
    let b3 = (((15 & 0x0F) << 4) | (((total_samples >> 32) & 0x0F) as u8)) as u8;
    let b4_7 = (total_samples as u32).to_be_bytes();
    sinfo.extend_from_slice(&[b0, b1, b2, b3]);
    sinfo.extend_from_slice(&b4_7);
    sinfo.extend_from_slice(&[0u8; 16]); // MD5

    buf.extend_from_slice(&sinfo);

    // Audio Frames
    for frame_idx in 0..num_frames {
        let mut frame_body = Vec::new();
        frame_body.extend_from_slice(&[0xFF, 0xF8, 0x19, 0x18]);
        encode_utf8_frame_num(frame_idx as u64, &mut frame_body);
        let c8 = flac_crc8(&frame_body);
        frame_body.push(c8);

        // Subframe 0 (Left): Musical Arpeggio
        frame_body.push(0x02);
        for i in 0..block_size {
            let t = (frame_idx as f64 * block_size as f64 + i as f64) / sample_rate as f64;
            let chord_t = t % 1.0;
            let freq_l = if chord_t < 0.25 {
                261.63 // C4
            } else if chord_t < 0.50 {
                329.63 // E4
            } else if chord_t < 0.75 {
                392.00 // G4
            } else {
                523.25 // C5
            };
            let sub_t = chord_t % 0.25;
            let env = (-sub_t * 6.0).exp();
            let val_l = ((2.0 * std::f64::consts::PI * freq_l * t).sin() * 18000.0 * env) as i16;
            frame_body.extend_from_slice(&val_l.to_be_bytes());
        }

        // Subframe 1 (Right): Bass Counterpoint
        frame_body.push(0x02);
        for i in 0..block_size {
            let t = (frame_idx as f64 * block_size as f64 + i as f64) / sample_rate as f64;
            let chord_t = t % 1.0;
            let freq_r = if chord_t < 0.5 { 130.81 } else { 196.00 }; // C3 / G3
            let env_r = 0.8 + 0.2 * (2.0 * std::f64::consts::PI * 2.0 * t).sin();
            let val_r = ((2.0 * std::f64::consts::PI * freq_r * t).sin() * 22000.0 * env_r) as i16;
            frame_body.extend_from_slice(&val_r.to_be_bytes());
        }

        let c16 = flac_crc16(&frame_body);
        frame_body.extend_from_slice(&c16.to_be_bytes());
        buf.extend_from_slice(&frame_body);
    }

    std::fs::write(path, buf)
}
